//! `paxon-core --api` and `--mcp` as processes: a script at the one core and an agent at the
//! other connect their stations over AXUDP on the loopback interface, exchange text and a
//! file, and disconnect.

#[path = "../../devices/tests/ports/mod.rs"]
mod ports;

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command as Process, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use paxon_link::lock;
use serde_json::{Value, json};

use ports::free_port;

const WAIT: Duration = Duration::from_secs(20);

/// The settings of a core with the call `call` and an AXUDP device from `local` to `remote`.
fn settings(dir: &Path, call: &str, local: u16, remote: u16) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let mut c = config::Config::default();
    c.general.language = "en".into();
    c.my_calls = vec![config::MyCall { call: call.into(), ssids: vec![0] }];
    let kind = config::DeviceKind::Axudp(config::AxudpSettings {
        host: "127.0.0.1".into(),
        remote_port: remote.into(),
        local_port: local.into(),
        keepalive: 0,
        parameters: format!("{}\nF 50\n@T2 5\n", config::DEFAULT_AX25_PARAMETERS),
        ..Default::default()
    });
    c.devices = vec![config::Device::new(kind)];
    let path = dir.join("paxon.toml");
    c.save(&path).unwrap();
    path
}

/// A program that is ended when dropped.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn core(settings: &Path) -> Running {
    let mut p = Process::new(env!("CARGO_BIN_EXE_paxon-core"));
    let core = Running(p.arg("--config").arg(settings).spawn().unwrap());
    let begun = Instant::now();
    while lock::running(settings).is_none() {
        assert!(begun.elapsed() < WAIT, "the core did not start");
        thread::sleep(Duration::from_millis(50));
    }
    core
}

/// `--api` or `--mcp`, talked to line by line.
struct Talk {
    program: Running,
    input: Option<ChildStdin>,
    lines: Receiver<Value>,
    /// Lines with events, and answers nobody has asked for yet.
    kept: Vec<Value>,
    id: u64,
}

impl Talk {
    fn start(args: &[&str], paths: &[(&str, &Path)]) -> Talk {
        let mut p = Process::new(env!("CARGO_BIN_EXE_paxon-core"));
        p.args(args);
        for (option, path) in paths {
            p.arg(option).arg(path);
        }
        let mut child = p.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                // (nothing but the protocol)
                let _ = tx.send(serde_json::from_str(&line).expect(&line));
            }
        });
        Talk { program: Running(child), input, lines, kept: Vec::new(), id: 0 }
    }

    fn say(&mut self, line: &Value) {
        writeln!(self.input.as_mut().unwrap(), "{line}").unwrap();
    }

    fn wait(&mut self, what: &str, f: impl Fn(&Value) -> bool) -> Value {
        let begun = Instant::now();
        loop {
            if let Some(i) = self.kept.iter().position(&f) {
                return self.kept.remove(i);
            }
            assert!(begun.elapsed() < WAIT, "no {what}: {:?}", self.kept);
            self.kept.extend(self.lines.recv_timeout(Duration::from_millis(50)));
        }
    }

    /// Calls a function of `--api`, without waiting; its number.
    fn begin(&mut self, name: &str, mut args: Value) -> u64 {
        self.id += 1;
        args["id"] = self.id.into();
        args["do"] = name.into();
        self.say(&args);
        self.id
    }

    fn end(&mut self, id: u64) -> Value {
        self.wait(&format!("answer {id}"), |v| v["id"] == id)
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        let id = self.begin(name, args);
        self.end(id)
    }

    /// A request of `--mcp`.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let id = self.id;
        self.say(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        self.end(id)["result"].take()
    }

    /// A call of a tool of `--mcp`.
    fn tool(&mut self, name: &str, args: Value) -> Value {
        let mut r = self.request("tools/call", json!({ "name": name, "arguments": args }));
        assert_eq!(r["isError"], false, "{r}");
        r["structuredContent"].take()
    }

    /// The end of the input; the exit code.
    fn close(mut self) -> Option<i32> {
        self.input = None;
        ended(&mut self.program)
    }
}

fn ended(p: &mut Running) -> Option<i32> {
    let begun = Instant::now();
    while begun.elapsed() < WAIT {
        if let Some(status) = p.0.try_wait().unwrap() {
            return status.code();
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("it did not end");
}

/// The text of an answer that the other station has sent.
fn received(answer: &Value) -> String {
    let blocks = answer["text"].as_array().unwrap_or_else(|| panic!("{answer}"));
    let of_it = blocks.iter().filter(|b| b["kind"] == "received");
    of_it.map(|b| b["text"].as_str().unwrap()).collect()
}

#[test]
fn a_script_and_an_agent_talk_over_two_cores() {
    let dir = tempfile::tempdir().unwrap();
    let (pa, pb) = (free_port(), free_port());
    let a = settings(&dir.path().join("A"), "TEST1", pa, pb);
    let b = settings(&dir.path().join("B"), "TEST2", pb, pa);
    let (out, into) = (dir.path().join("out"), dir.path().join("in"));
    std::fs::create_dir_all(&out).unwrap();
    std::fs::create_dir_all(&into).unwrap();

    // a script needs a core, an agent is told once it calls
    let none = Talk::start(&["--api"], &[("--config", &a)]);
    assert_eq!(none.close(), Some(2));
    let mut agent = Talk::start(&["--mcp"], &[("--config", &b), ("--files", &into)]);
    let hello = agent.request(
        "initialize",
        json!({
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": { "name": "test-agent", "version": "1" },
        }),
    );
    assert_eq!(hello["serverInfo"]["name"], "paxon");
    let r = agent.request("tools/call", json!({ "name": "status" }));
    assert_eq!(r["isError"], true);
    assert!(r["content"][0]["text"].as_str().unwrap().contains("no core runs"), "{r}");

    let _core_a = core(&a);
    let core_b = core(&b);
    let mut script = Talk::start(&["--api"], &[("--config", &a), ("--files", &out)]);
    script.say(&json!({ "do": "events", "on": true }));
    let s = script.call("status", json!({}));
    assert_eq!((&s["ok"], &s["my_calls"][0]), (&true.into(), &"TEST1".into()), "{s}");
    assert_eq!(s["ports"][0]["type"], "axudp");
    assert_eq!(agent.tool("status", json!({}))["my_calls"][0], "TEST2");

    // the connection
    let c = script.call("connect", json!({ "call": "TEST2" }));
    assert_eq!((&c["ok"], &c["state"]), (&true.into(), &"connected".into()), "{c}");
    let channel = c["channel"].clone();
    let up = script.wait("event", |v| v["event"] == "connected");
    assert_eq!((&up["call"], &up["outgoing"]), (&"TEST2".into(), &true.into()));
    let there = agent.tool("channels", json!({}))["channels"][0].take();
    assert_eq!((&there["call"], &there["outgoing"]), (&"TEST1".into(), &false.into()));
    let agents = there["channel"].clone();

    // text both ways: the script waits for the answer while the agent reads and writes
    let line = json!({ "channel": channel, "text": "Hello, Grüße", "until": "bye", "wait": 15 });
    let waiting = script.begin("send", line);
    let read = agent.tool("read", json!({ "channel": agents, "until": "Grüße", "wait": 15 }));
    assert!(received(&read).contains("Hello, Grüße"), "{read}");
    agent.tool("send", json!({ "channel": agents, "text": "nice to read you\nbye" }));
    let answer = script.end(waiting);
    assert_eq!(answer["ended"], "until", "{answer}");
    assert_eq!(received(&answer).trim_end(), "nice to read you\nbye");

    // the frames
    let m = script.call("monitor", json!({ "calls": "TEST2" }));
    let frames = m["frames"].as_array().unwrap();
    let said = |f: &&Value| f["text"].as_str().is_some_and(|t| t.contains("nice to read you"));
    let f = frames.iter().find(said).unwrap_or_else(|| panic!("{m}"));
    assert_eq!(
        (&f["from"], &f["to"], &f["sent"]),
        (&"TEST2".into(), &"TEST1".into(), &false.into())
    );

    // a file, and nothing from beside the folder
    let data: Vec<u8> = (0..3000u32).map(|n| (n * 7 % 251) as u8).collect();
    std::fs::write(out.join("data.bin"), &data).unwrap();
    let r = script.call("send_file", json!({ "channel": channel, "file": "../A/paxon.toml" }));
    assert!(r["error"].as_str().unwrap().contains("not in the folder"), "{r}");
    let r = script.call("send_file", json!({ "channel": channel, "file": "data.bin" }));
    assert_eq!((&r["ok"], &r["bytes"]), (&true.into(), &3000.into()), "{r}");
    let begun = Instant::now();
    loop {
        let list = agent.tool("received_file", json!({}));
        if list["files"].as_array().unwrap().iter().any(|f| f["name"] == "data.bin") {
            break;
        }
        assert!(begun.elapsed() < WAIT, "not received: {list}");
        thread::sleep(Duration::from_millis(100));
    }
    agent.tool("received_file", json!({ "name": "data.bin" }));
    assert_eq!(std::fs::read(into.join("data.bin")).unwrap(), data);

    // the end
    let d = script.call("disconnect", json!({ "channel": channel }));
    assert_eq!(d["state"], "disconnected", "{d}");
    let gone = agent.tool("read", json!({ "channel": agents, "wait": 15 }));
    assert_eq!(gone["ended"], "disconnected", "{gone}");

    // what a script has connected ends with it
    let c = script.call("connect", json!({ "call": "TEST2" }));
    assert_eq!(c["state"], "connected", "{c}");
    assert_eq!(script.close(), Some(0));
    let channels = |agent: &mut Talk| agent.tool("channels", json!({}))["channels"].take();
    let begun = Instant::now();
    while channels(&mut agent) != json!([]) {
        assert!(begun.elapsed() < WAIT, "still connected");
        thread::sleep(Duration::from_millis(50));
    }
    let log = std::fs::read_to_string(a.with_file_name("paxon-core.log")).unwrap();
    assert!(log.contains("calls \"TEST2\"") && log.contains("script ("), "{log}");

    // a core that goes, and comes again
    drop(core_b);
    let begun = Instant::now();
    while agent.request("tools/call", json!({ "name": "status" }))["isError"] == false {
        assert!(begun.elapsed() < WAIT, "the core is still there");
        thread::sleep(Duration::from_millis(50));
    }
    let _core_b = core(&b);
    assert_eq!(agent.tool("status", json!({}))["my_calls"][0], "TEST2");
    assert_eq!(agent.close(), Some(0));
}

/// The core on another computer, reached with an access line in a file, and its PaxNet.
#[test]
fn a_script_works_a_core_on_another_computer() {
    let dir = tempfile::tempdir().unwrap();
    let file = settings(dir.path(), "TEST1", free_port(), free_port());
    let at = format!("127.0.0.1:{}", free_port());
    let mut c = config::Config::load(&file).unwrap();
    c.general.listen = at.clone();
    let node = config::NodeSettings { call: "DB0NOD".into(), ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Node(node)));
    c.save(&file).unwrap();
    let clients = paxon_base::paths::clients_path(&file);
    let key = paxon_link::clients::change(&clients, |c| c.add("robot", "2026-12-31".into()));
    let key = key.unwrap().to_text().replace('-', "");
    let line =
        paxon_link::access::Access { name: "robot".into(), key, relay: None, address: Some(at) };
    let access = dir.path().join("access.txt");
    std::fs::write(&access, format!("{}\n", line.to_line())).unwrap();
    let nonsense = dir.path().join("nonsense.txt");
    std::fs::write(&nonsense, "no line\n").unwrap();
    assert_eq!(Talk::start(&["--api"], &[("--access", &nonsense)]).close(), Some(2));

    let _core = core(&file);
    let mut script = Talk::start(&["--api"], &[("--access", &access)]);
    let s = script.call("status", json!({}));
    assert_eq!(s["paxnet"], json!(["DB0NOD"]), "{s}");
    let c = script.call("connect", json!({ "call": "DB0NOD", "port": "paxnet" }));
    assert_eq!(c["state"], "connected", "{c}");
    let read = json!({ "channel": c["channel"], "after": c["next"], "until": "=>", "wait": 15 });
    let hello = script.call("read", read);
    assert!(received(&hello).contains("PaxNet"), "{hello}");
    assert_eq!(script.close(), Some(0));
}
