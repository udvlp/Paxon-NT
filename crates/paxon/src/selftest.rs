//! `--selftest-axudp`: two cores over real UDP sockets on 127.0.0.1, each with an AXUDP port
//! pointed at the other. Connects, sends text both ways, sends a file with Didadit and one
//! with AutoBin (as the send wizard queues them) and disconnects; proves the device adapter
//! (`ports`) together with the core and the program's transfer hooks.

use portable::time::{Duration, Instant};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use paxcore::PortId;
use paxcore::testing::{CH1, CON1};
use paxcore::{
    ChannelInfo, Command, CoreHandle, DeviceKind, DeviceStatus, Event, MyCall, OutputKind, Settings,
};

use crate::ext::AppExtensions;
use crate::ports::Devices;
use crate::sendfile::{self, FileEntry, Options, SendProtocol};
use crate::state::{ExtSettings, Folders, Shared};

const TIMEOUT: Duration = Duration::from_secs(15);
/// Time allowed for one file transfer.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(60);

/// A UDP port free just now.
fn free_port() -> Result<u16, String> {
    let s = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    Ok(s.local_addr().map_err(|e| e.to_string())?.port())
}

struct Station {
    name: &'static str,
    core: CoreHandle,
    log: Vec<Event>,
    /// The program's hooks (file transfers) with their folders.
    shared: Arc<Shared>,
}

/// The hooks of the program with their folders below `dir`.
fn shared_in(dir: &Path) -> Arc<Shared> {
    let folders = Folders {
        reception: dir.join("Empfang"),
        remote: dir.join("Remote"),
        incomplete: dir.join("Incomplete Files"),
        sounds: dir.join("Sound"),
        station_keys: dir.join("Station Keys"),
        data: Some(dir.to_path_buf()),
    };
    Arc::new(Shared::new(
        stationdb::StationDatabase::new(),
        ExtSettings::new(&config::Config::default(), folders),
    ))
}

impl Station {
    fn start(name: &'static str, call: &str, local: u16, remote: u16, dir: &Path) -> Station {
        let settings = Settings { my_calls: vec![MyCall::new(call, &[0])], ..Settings::default() };
        let shared = shared_in(dir);
        let ext = Arc::new(AppExtensions::new(shared.clone()));
        let core = CoreHandle::spawn(settings, ext, Arc::new(Devices::default()), None, None);
        // short timers (F: IRTT 500 ms, @T2: 50 ms), the device as the program builds it
        let parameters = format!("{}\nF 50\n@T2 5\n", config::DEFAULT_AX25_PARAMETERS);
        let device = DeviceKind::Axudp(config::AxudpSettings {
            host: "127.0.0.1".into(),
            remote_port: remote.into(),
            local_port: local.into(),
            keepalive: 0,
            parameters,
            ..Default::default()
        });
        core.send(Command::AddPort { port: PortId(0), device, saved: Vec::new() });
        Station { name, core, log: Vec::new(), shared }
    }

    /// Waits for an event (looking at those seen before as well) that `f` accepts.
    fn wait(&mut self, what: &str, f: impl Fn(&Event) -> bool) -> Result<Event, String> {
        if let Some(e) = self.log.iter().find(|e| f(e)) {
            return Ok(e.clone());
        }
        let end = Instant::now() + TIMEOUT;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.core.events().recv_timeout(left) {
                Ok(e) => {
                    self.log.push(e.clone());
                    if f(&e) {
                        return Ok(e);
                    }
                }
                Err(_) => {
                    return Err(format!(
                        "{}: timeout waiting for {what}; events: {:#?}",
                        self.name, self.log
                    ));
                }
            }
        }
    }

    /// Takes the events that have come, waiting up to `d` for the first.
    fn pump(&mut self, d: Duration) {
        if let Ok(e) = self.core.events().recv_timeout(d) {
            self.log.push(e);
            while let Ok(e) = self.core.events().try_recv() {
                self.log.push(e);
            }
        }
    }

    /// Whether the last CanCancel event of `channel` says that no transfer runs.
    fn transfer_ended(&self, channel: usize) -> bool {
        self.log
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::CanCancel { channel: c, can } if *c == channel => Some(!can),
                _ => None,
            })
            .unwrap_or(false)
    }

    /// The last state of the connection of `channel`.
    fn channel(&self, channel: usize) -> Option<ChannelInfo> {
        self.log.iter().rev().find_map(|e| match e {
            Event::Channel { info: i } if i.channel == channel => Some(i.clone()),
            _ => None,
        })
    }

    fn received(&self, channel: usize) -> String {
        self.log
            .iter()
            .filter_map(|e| match e {
                Event::Output { channel: c, kind: OutputKind::Received, text } if *c == channel => {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect()
    }

    fn wait_text(&mut self, channel: usize, s: &str) -> Result<(), String> {
        let s = s.to_string();
        let mut seen = self.received(channel);
        let end = Instant::now() + TIMEOUT;
        while !seen.contains(&s) {
            let left = end.saturating_duration_since(Instant::now());
            match self.core.events().recv_timeout(left) {
                Ok(e) => {
                    if let Event::Output { channel: c, kind: OutputKind::Received, text } = &e
                        && *c == channel
                    {
                        seen.push_str(text);
                    }
                    self.log.push(e);
                }
                Err(_) => {
                    return Err(format!(
                        "{}: timeout waiting for {s:?}, received {seen:?}",
                        self.name
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Bytes that are not text: all values, in a pattern that does not repeat soon.
fn test_data(len: usize, seed: u32) -> Vec<u8> {
    let mut x = seed.wrapping_mul(2654435761).max(1);
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 7) as u8
        })
        .collect()
}

/// A folder of its own below the temporary folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<TempDir, String> {
        let base = std::env::temp_dir();
        for i in 0..1000u32 {
            let p = base.join(format!("paxon-selftest-{}-{i}", std::process::id()));
            if portable::fs::create_dir(&p).is_ok() {
                return Ok(TempDir(p));
            }
        }
        Err("no temporary folder".into())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = portable::fs::remove_dir_all(&self.0);
    }
}

/// Sends `file` from A to B on channel 1 as the send wizard does and waits until B has stored
/// it with the same content.
fn send_file(
    a: &mut Station,
    b: &mut Station,
    file: &Path,
    protocol: SendProtocol,
    say: &mut impl FnMut(&str),
) -> Result<(), String> {
    a.channel(1).ok_or("A: no connection on channel 1")?;
    let opts = Options::new(protocol);
    let to_send =
        sendfile::file_to_send(&FileEntry::new(file), &opts).map_err(|e| e.to_string())?;
    let count_a = a.log.len();
    let count_b = b.log.len();
    a.core.send(Command::SendFile { channel: CH1, file: to_send });
    let want = portable::fs::read(file).map_err(|e| e.to_string())?;
    let target = b.shared.settings().folders.reception.join(file.file_name().unwrap());
    let end = Instant::now() + TRANSFER_TIMEOUT;
    loop {
        a.pump(Duration::from_millis(20));
        b.pump(Duration::from_millis(20));
        let a_done = a.log.len() > count_a && a.transfer_ended(1);
        let b_done = b.log.len() > count_b && b.transfer_ended(1);
        if a_done && b_done && portable::fs::read(&target).is_ok_and(|got| got == want) {
            break;
        }
        if Instant::now() > end {
            let mut text = String::new();
            for e in &a.log[count_a..] {
                if let Event::Output { text: t, .. } = e {
                    text.push_str(t);
                }
            }
            return Err(format!(
                "{protocol:?}: {} not received in time (A ended {a_done}, B ended {b_done}); A shows {text:?}",
                target.display()
            ));
        }
    }
    let progress = a.log[count_a..].iter().any(|e| {
        matches!(e, Event::Transfer { channel: CH1, progress: Some(p) } if p.total == want.len() as u64)
    });
    if !progress {
        return Err(format!("{protocol:?}: A reported no progress"));
    }
    say(&format!(
        "A -> B: {} ({} bytes) with {protocol:?} arrived intact",
        file.file_name().unwrap().to_string_lossy(),
        want.len()
    ));
    Ok(())
}

/// Runs the test; `say` gets a line per step.
pub fn axudp(mut say: impl FnMut(&str)) -> Result<(), String> {
    let tmp = TempDir::new()?;
    let (dir_a, dir_b) = (tmp.0.join("A"), tmp.0.join("B"));
    for d in [&dir_a, &dir_b] {
        portable::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let (pa, pb) = (free_port()?, free_port()?);
    say(&format!("AXUDP 127.0.0.1: A on {pa}, B on {pb}"));
    let mut a = Station::start("A", "TEST1", pa, pb, &dir_a);
    let mut b = Station::start("B", "TEST2", pb, pa, &dir_b);
    for s in [&mut a, &mut b] {
        match s.wait(
            "port status",
            |e| matches!(e, Event::PortStatus { status, .. } if *status != DeviceStatus::Init),
        )? {
            Event::PortStatus { status: DeviceStatus::Ready, detail, .. } => say(&format!(
                "{}: {}",
                s.name,
                crate::status_text::port_text(DeviceStatus::Ready, &detail)
            )),
            e => return Err(format!("{}: port not ready: {e:?}", s.name)),
        }
    }

    a.core.send(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: Some(CH1),
        port: PortId(0),
        radio: None,
        my_call: "TEST1".into(),
        path: "TEST2".into(),
    });
    match a.wait("connect result", |e| matches!(e, Event::ConnectResult { .. }))? {
        Event::ConnectResult { result: Ok(()), .. } => {}
        e => return Err(format!("A: connect refused: {e:?}")),
    }
    a.wait("A connected", |e| matches!(e, Event::Connected { channel: CH1, .. }))?;
    b.wait("B connected", |e| matches!(e, Event::Connected { channel: CH1, .. }))?;
    say("connected TEST1 -> TEST2");

    a.core.send(Command::SendText { channel: CON1, text: "Hallo von A, Grüße\n".into() });
    b.wait_text(1, "Hallo von A, Grüße\n")?;
    say("A -> B: text arrived");
    b.core.send(Command::SendText { channel: CON1, text: "Antwort von B\n".into() });
    a.wait_text(1, "Antwort von B\n")?;
    say("B -> A: text arrived");

    for (name, protocol, len, seed) in [
        ("didadit.bin", SendProtocol::Didadit, 9000, 1),
        ("autobin.bin", SendProtocol::AutoBin, 7000, 2),
        ("yapp.bin", SendProtocol::Yapp, 5000, 3),
    ] {
        let file = dir_a.join(name);
        portable::fs::write(&file, test_data(len, seed)).map_err(|e| e.to_string())?;
        send_file(&mut a, &mut b, &file, protocol, &mut say)?;
    }

    a.core.send(Command::Disconnect { channel: CH1 });
    a.wait("A disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }))?;
    b.wait("B disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }))?;
    say("disconnected");

    a.core.shutdown(false);
    b.core.shutdown(false);
    Ok(())
}
