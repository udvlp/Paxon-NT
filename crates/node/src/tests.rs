use ax25::{Control, Unnumbered};

use super::*;

mod login;

const NODE: &str = "DB0NOD";
const CALLER: &str = "DG1FAZ-1";
const FAR: &str = "DB0TST";
const RADIO: Port = Port(4);
const NET: Port = Port(7);

fn call(s: &str) -> Callsign {
    Callsign::parse(s).unwrap()
}

/// "A* B": A has repeated.
fn via(s: &str) -> Vec<Digi> {
    s.split_whitespace()
        .map(|w| Digi { call: call(w.trim_end_matches('*')), repeated: w.ends_with('*') })
        .collect()
}

fn config() -> Config {
    Config {
        calls: vec![call(NODE), call("DB0NOD-1")],
        version: "4.0.1".into(),
        own: vec![call("DL1OWN")],
        ports: vec![
            PortConfig {
                port: RADIO,
                number: 1,
                name: "430 MHz".into(),
                users: true,
                ..PortConfig::default()
            },
            PortConfig {
                port: NET,
                number: 2,
                name: "AXUDP".into(),
                users: true,
                ..PortConfig::default()
            },
        ],
        ..Config::default()
    }
}

/// The node, and what the stations around it get.
struct Bed {
    node: Node,
    ms: u64,
}

impl Bed {
    fn new(config: Config) -> Bed {
        let mut b = Bed { node: Node::new(config, 1), ms: 0 };
        // the destination is heard on the second port
        b.hear(NET, FAR, "");
        b
    }

    fn now(&self) -> Clock {
        let wall = jiff::civil::date(2026, 12, 24).at(14, 5, 0, 0);
        Clock { ms: self.ms, wall, unix: UNIX + (self.ms / 1000) as i64 }
    }

    fn input(&mut self, i: Input) -> Vec<Action> {
        self.node.input(self.now(), i);
        self.node.take_actions()
    }

    fn wait(&mut self, ms: u64) -> Vec<Action> {
        self.ms += ms;
        self.node.poll(self.now());
        self.node.take_actions()
    }

    fn hear(&mut self, port: Port, src: &str, path: &str) {
        let frame = Frame {
            src: call(src),
            dest: call("QST"),
            via: via(path),
            control: Control::U(Unnumbered::Ui),
            v2: true,
            cmd: true,
            ..Frame::default()
        };
        assert!(self.input(Input::Heard { port, frame }).is_empty());
    }

    /// A SABM that has gone out on the second port.
    fn sabm(&mut self, src: &str, dest: &str) -> Vec<Action> {
        let control = Control::U(Unnumbered::Sabm);
        let (src, dest) = (call(src), call(dest));
        let frame = Frame { src, dest, control, v2: true, cmd: true, pf: true, ..Frame::default() };
        self.input(Input::Sent { port: NET, frame })
    }

    fn incoming(&mut self, port: Port, my: &str, peer: &str, back: &str) -> (LinkId, Vec<Action>) {
        let link = self.node.new_link();
        let i = Input::Incoming { link, port, my: call(my), peer: call(peer), via: via(back) };
        (link, self.input(i))
    }

    /// A visitor at the prompt.
    fn visitor(&mut self) -> LinkId {
        let (link, a) = self.incoming(RADIO, NODE, CALLER, "");
        assert_eq!(a[0], Action::Accept { link });
        let t = self.room(link, 8);
        assert!(text(&t, link).ends_with("=>"), "{t:?}");
        link
    }

    fn room(&mut self, link: LinkId, frames: usize) -> Vec<Action> {
        self.input(Input::Room { link, frames, most: 8 })
    }

    /// A line of the visitor, and what comes back.
    fn line(&mut self, link: LinkId, line: &str) -> String {
        self.room(link, 8);
        let a = self.data(link, line);
        text(&a, link)
    }

    fn data(&mut self, link: LinkId, data: &str) -> Vec<Action> {
        self.input(Input::Data { link, pid: PID_TEXT, data: data.into() })
    }
}

/// The text the actions send on a link.
fn text(actions: &[Action], to: LinkId) -> String {
    let sent = actions.iter().filter_map(|a| match a {
        Action::Send { link, pid: PID_TEXT, data } if *link == to => Some(&data[..]),
        _ => None,
    });
    String::from_utf8(sent.flatten().copied().collect()).unwrap()
}

/// The one connect among the actions: link, port, calls, digipeaters.
fn connect(actions: &[Action]) -> (LinkId, Port, String, String) {
    let mut all = actions.iter().filter_map(|a| match a {
        Action::Connect { link, port, my, peer, via } => {
            let marks: Vec<String> = via
                .iter()
                .map(|d| format!("{}{}", d.call, if d.repeated { "*" } else { "" }))
                .collect();
            Some((*link, *port, format!("{my}>{peer}"), marks.join(" ")))
        }
        _ => None,
    });
    let c = all.next().unwrap_or_else(|| panic!("{actions:?}"));
    assert_eq!(all.next(), None);
    c
}

#[test]
fn a_connect_through_the_node() {
    let mut b = Bed::new(config());
    let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
    let (far, port, calls, path) = connect(&a);
    assert_eq!((port, calls.as_str()), (NET, "DG1FAZ-1>DB0TST"));
    assert_eq!(path, "DB0NOD*");
    assert_eq!(a.len(), 1, "no answer before the destination has given one");
    assert_eq!(b.input(Input::Up { link: far })[0], Action::Accept { link: near });

    // what comes on one goes out on the other, whatever its PID
    b.room(near, 8);
    b.room(far, 8);
    let data = vec![1, 2, 3];
    let a = b.input(Input::Data { link: near, pid: 0xCF, data: data.clone() });
    assert_eq!(a, [Action::Send { link: far, pid: 0xCF, data }]);
    assert_eq!(text(&b.data(far, "welcome\r"), near), "welcome\r");

    // the end of one is that of the other, after its data
    let a = b.input(Input::Down { link: far, reason: Reason::Normal });
    let end = Action::Disconnect { link: near, after_data: true };
    assert_eq!(a, [Action::SetRoom { link: near, frames: 0 }, end]);
    assert!(b.input(Input::Down { link: near, reason: Reason::Normal }).is_empty());
    assert!(b.node.links.is_empty());
}

/// The node DB0NOD-0 to -3 with a mailbox on its second port that has one of its calls.
fn with_mailbox(line: &str) -> Bed {
    let mut c = config();
    c.calls = (0..4).map(|n| call(&format!("DB0NOD-{n}"))).collect();
    c.links = vec![LinkConfig::parse(line).unwrap()];
    Bed::new(c)
}

/// FlexNet's `$` and `#`: a station whose link is not measured; with `#` only the sysop sees
/// it, but who knows its call gets there.
#[test]
fn a_station_the_users_do_not_see() {
    for (sign, hidden) in [("$", false), ("#", true)] {
        let mut b = with_mailbox(&format!("2 DB0SVC-8 {sign}"));
        let link = b.visitor();
        for sysop in [false, true] {
            b.node.links.get_mut(&link).unwrap().session().unwrap().sysop = sysop;
            let seen = sysop || !hidden;
            let links = b.line(link, "l\r");
            assert_eq!(links.contains("DB0SVC-8"), seen, "{sign} {sysop}: {links}");
            assert_eq!(links.contains("Local") && links.contains("up"), seen, "{links}");
            assert_eq!(b.line(link, "d\r").contains("DB0SVC"), seen, "{sign} {sysop}");
            let dest = b.line(link, "d db0svc\r");
            assert_eq!(dest.contains("no such destination"), !seen, "{sign} {sysop}: {dest}");
            let found = b.line(link, "find db0svc-8\r");
            assert_eq!(found.contains("is a destination"), seen, "{sign} {sysop}: {found}");
            assert!(seen || !found.contains("neighbour"), "{found}");
        }
        b.node.links.get_mut(&link).unwrap().session().unwrap().sysop = false;
        b.room(link, 8);
        let a = b.data(link, "c db0svc-8\r");
        assert_eq!(connect(&a).1, NET, "{sign}");
    }
}

/// A mailbox behind one of the node's own calls, also the one the node has its name from: it
/// gets the connects to this call, and the node takes them while it is away.
#[test]
fn a_station_behind_a_call_of_the_node() {
    for (mailbox, digi) in [("DB0NOD-2", "DB0NOD*"), ("DB0NOD", "DB0NOD-1*")] {
        let mut b = with_mailbox(&format!("2 {mailbox} LOCAL"));
        let (near, a) = b.incoming(RADIO, mailbox, CALLER, "");
        let (far, port, calls, path) = connect(&a);
        assert_eq!((port, calls), (NET, format!("DG1FAZ-1>{mailbox}")));
        assert_eq!(path, digi, "not the mailbox's own call");
        assert_eq!(a.len(), 1);
        assert_eq!(b.input(Input::Up { link: far })[0], Action::Accept { link: near });
        assert!(b.wait(60_000).is_empty(), "nothing is given up that is up");
        b.room(near, 8);
        assert_eq!(text(&b.data(far, "MailBox\r"), near), "MailBox\r");
        b.input(Input::Down { link: far, reason: Reason::Normal });
        b.input(Input::Down { link: near, reason: Reason::Normal });

        // the other calls are the node
        let (link, a) = b.incoming(RADIO, "DB0NOD-3", CALLER, "");
        assert_eq!(a[0], Action::Accept { link });
        // from there it is reached, too
        b.room(link, 8);
        let a = b.data(link, &format!("c {mailbox}\r"));
        assert_eq!(connect(&a).1, NET);
        b.input(Input::Down { link, reason: Reason::Normal });

        // it refuses: the caller is at the prompt
        let (near, a) = b.incoming(RADIO, mailbox, CALLER, "");
        let a = b.input(Input::Down { link: connect(&a).0, reason: Reason::Busy });
        assert_eq!(a[0], Action::Accept { link: near });
        assert!(text(&b.room(near, 8), near).ends_with("=>"));
        assert!(b.line(near, "l\r").contains("down"));
        // and so is the next one, at once
        let (link, a) = b.incoming(RADIO, mailbox, "DL9ZZZ", "");
        assert_eq!(a[0], Action::Accept { link });
        // until it is heard again
        b.hear(NET, mailbox, "");
        assert!(b.line(near, "l\r").contains("up"));
        let (_, a) = b.incoming(RADIO, mailbox, "DL8YYY", "");
        assert_eq!(connect(&a).1, NET);
    }
}

#[test]
fn a_station_behind_a_call_of_the_node_that_does_not_answer() {
    let mut b = with_mailbox("2 DB0NOD-2 LOCAL");
    let (near, a) = b.incoming(RADIO, "DB0NOD-2", CALLER, "");
    let (far, ..) = connect(&a);
    assert!(b.wait(19_000).is_empty());
    let a = b.wait(1000);
    assert!(a.contains(&Action::Disconnect { link: far, after_data: false }), "{a:?}");
    assert!(a.contains(&Action::Accept { link: near }), "{a:?}");
    assert!(text(&b.room(near, 8), near).ends_with("=>"));
    // the end of the attempt does not touch the visitor
    b.input(Input::Down { link: far, reason: Reason::LinkFailure });
    assert!(b.line(near, "p\r").contains("AXUDP"));
    // it is tried again after a time
    b.wait(179_000);
    let (link, a) = b.incoming(RADIO, "DB0NOD-2", "DL9ZZZ", "");
    assert_eq!(a[0], Action::Accept { link });
    b.wait(1000);
    let (_, a) = b.incoming(RADIO, "DB0NOD-2", "DL8YYY", "");
    assert_eq!(connect(&a).1, NET);
}

/// The caller over AXUDP gives up after ten seconds: the node counts the SABMs it has sent for
/// nothing, and takes the place of the station before.
#[test]
fn a_station_that_does_not_answer_a_few_connects() {
    let mut b = with_mailbox("2 DB0NOD-2 #");
    let (near, a) = b.incoming(RADIO, "DB0NOD-2", CALLER, "");
    let (far, ..) = connect(&a);
    b.sabm(CALLER, "DB0NOD-2");
    for _ in 0..3 {
        b.wait(1000);
        // (one of somebody else does not count)
        b.sabm("DL2ABC", "DB0NOD-2");
        assert!(b.sabm(CALLER, "DB0NOD-2").is_empty());
    }
    b.wait(1000);
    b.sabm(CALLER, "DB0NOD-2");
    let a = b.wait(1);
    assert!(a.contains(&Action::Disconnect { link: far, after_data: false }), "{a:?}");
    assert!(a.contains(&Action::Accept { link: near }), "{a:?}");
    let (link, a) = b.incoming(RADIO, "DB0NOD-2", "DL9ZZZ", "");
    assert_eq!(a[0], Action::Accept { link }, "the next one at once");
}

/// A caller who gives up before the node does, and a visitor whose connect fails: the next one
/// gets the node.
#[test]
fn a_caller_gives_up_a_station_that_does_not_answer() {
    for tries in [1, 2] {
        let mut b = with_mailbox("2 DB0NOD-2 LOCAL");
        let (near, _) = b.incoming(RADIO, "DB0NOD-2", CALLER, "");
        for _ in 0..tries {
            b.sabm(CALLER, "DB0NOD-2");
        }
        b.input(Input::Down { link: near, reason: Reason::Normal });
        let (link, a) = b.incoming(RADIO, "DB0NOD-2", "DL9ZZZ", "");
        assert_eq!(a[0] == Action::Accept { link }, tries == 2, "{a:?}");
    }
    let mut b = with_mailbox("2 DB0NOD-2 LOCAL");
    let v = b.visitor();
    let (far, ..) = connect(&b.data(v, "c -2\r"));
    let a = b.input(Input::Down { link: far, reason: Reason::LinkFailure });
    assert_eq!(text(&a, v), "*** failure with DB0NOD-2\r\r=>");
    assert!(b.line(v, "l\r").contains("down"));
    let (link, a) = b.incoming(RADIO, "DB0NOD-2", "DL9ZZZ", "");
    assert_eq!(a[0], Action::Accept { link });
}

/// FlexNet's `@`: the node connects the station now and then, UA or DM is the answer, and
/// disconnects at once. While there is none, callers get the node without waiting.
#[test]
fn the_link_to_a_station_is_tested() {
    let mut b = with_mailbox("2 DB0NOD-2 @");
    let v = b.visitor();
    assert!(b.line(v, "l\r").contains("-/-     connecting"));
    let a = b.wait(3000);
    let (test, port, calls, path) = connect(&a);
    assert_eq!((port, calls.as_str(), path.as_str()), (NET, "DB0NOD>DB0NOD-2", ""));
    // UA after 0.8 s
    b.wait(800);
    let a = b.input(Input::Up { link: test });
    assert_eq!(a, [Action::Disconnect { link: test, after_data: false }]);
    assert!(b.data(test, "MailBox\r").is_empty());
    assert!(b.input(Input::Down { link: test, reason: Reason::Normal }).is_empty());
    let l = b.line(v, "l\r");
    assert!(l.contains("DB0NOD-2 @") && l.contains("8/-     up"), "{l}");
    let (_, a) = b.incoming(RADIO, "DB0NOD-2", CALLER, "");
    connect(&a);

    // DM: it takes no connect of the node, and is there
    let (test, ..) = connect(&b.wait(180_000));
    b.wait(400);
    b.input(Input::Down { link: test, reason: Reason::Busy });
    assert!(b.line(v, "l\r").contains("7/-     up"), "the mean");
    let l = b.line(v, "l *\r");
    assert!(l.contains("2 DB0NOD-2       -     4    8\r"), "{l}");

    // no answer
    let (test, ..) = connect(&b.wait(180_000));
    for _ in 0..5 {
        b.sabm("DB0NOD", "DB0NOD-2");
    }
    let a = b.wait(1);
    assert_eq!(a, [Action::Disconnect { link: test, after_data: false }]);
    // (the end of the test tells nothing)
    b.input(Input::Down { link: test, reason: Reason::Normal });
    assert!(b.line(v, "l\r").contains("-/-     down"));
    let (link, a) = b.incoming(RADIO, "DB0NOD-2", "DL9ZZZ", "");
    assert_eq!(a[0], Action::Accept { link });
    assert_eq!(b.line(v, "c -2\r"), "*** failure with DB0NOD-2\r\r=>");
    // it stays so as long as the tests fail
    for _ in 0..5 {
        let (test, ..) = connect(&b.wait(60_000));
        b.input(Input::Down { link: test, reason: Reason::LinkFailure });
        assert!(b.line(v, "l\r").contains("down"));
    }
    // heard again: tried at once, and tested
    b.hear(NET, "DB0NOD-2", "");
    let (_, a) = b.incoming(RADIO, "DB0NOD-2", "DL8YYY", "");
    assert_eq!(connect(&a).1, NET);
    let (test, _, calls, _) = connect(&b.wait(2000));
    assert_eq!(calls, "DB0NOD>DB0NOD-2");
    b.input(Input::Down { link: test, reason: Reason::Busy });
    assert!(b.line(v, "l\r").contains("1/-     up"));
}

/// A node whose calls all belong to the program can test nothing, and has nothing to do.
#[test]
fn without_a_call_nothing_is_tested() {
    let mut b = with_mailbox("2 DB0ABC-8 @");
    b.node.poll(b.now());
    let calls = b.node.config().calls.clone();
    b.node.set_config(Config { calls: Vec::new(), ..b.node.config().clone() });
    for ms in [4000, 5000] {
        b.ms = ms;
        assert!(b.node.poll(b.now()).is_none_or(|next| next > ms + 100));
        assert!(b.node.take_actions().is_empty());
    }
    b.node.set_config(Config { calls, ..b.node.config().clone() });
    b.wait(0);
    assert_eq!(connect(&b.wait(3000)).2, "DB0NOD>DB0ABC-8");
}

/// A line for those at the prompt; who is connected onwards or passes through gets none.
#[test]
fn a_line_for_other_visitors() {
    let mut b = Bed::new(config());
    let (one, two) = (b.visitor(), b.incoming(NET, NODE, "DL2ABC-7", "").0);
    b.room(two, 8);
    b.room(one, 8);
    let a = b.data(one, "talk dl2abc how are\x07 you?\r");
    assert_eq!(text(&a, one), "*** sent to 1 station\r\r=>");
    assert_eq!(text(&a, two), "\r\r*** talk from DG1FAZ-1: how are you?\r\r=>");
    // the characters of the sender
    b.room(two, 8);
    b.room(one, 8);
    let data = b"t DL2ABC-7 Gr\xfc\xdfe\r".to_vec();
    let a = b.input(Input::Data { link: one, pid: PID_TEXT, data });
    let got = |a: &Action| {
        matches!(a, Action::Send { link, data, .. }
        if *link == two && data.windows(5).any(|w| w == b"Gr\xfc\xdfe"))
    };
    assert!(a.iter().any(got), "{a:?}");
    for (line, answer) in [
        ("t dl2abc-1 hello\r", "*** DL2ABC-1 is not here"),
        ("t dg1faz hello\r", "*** DG1FAZ is not here"),
        ("t dl2abc\r", "*** usage: TALK call text"),
        ("t\r", "*** usage: TALK call text"),
        ("t * hello\r", "*** sysop only"),
    ] {
        assert_eq!(b.line(one, line), format!("{answer}\r\r=>"), "{line}");
    }
    // the sysop to all
    let (sysop, _) = b.incoming(Port::PROGRAM, NODE, "DL1OWN", "");
    for l in [one, two, sysop] {
        b.room(l, 8);
    }
    let a = b.data(sysop, "talk * back in 5 min\r");
    assert_eq!(text(&a, sysop), "*** sent to 2 stations\r\r=>");
    for l in [one, two] {
        assert_eq!(text(&a, l), "\r\r*** talk from DL1OWN: back in 5 min\r\r=>");
    }
    // the line of a text stays one
    b.data(sysop, "write i\r");
    b.room(sysop, 8);
    b.room(one, 8);
    let a = b.data(one, "t dl1own hello\r");
    assert_eq!(text(&a, sysop), "\r*** talk from DG1FAZ-1: hello\r\r");
    // connected onwards
    b.room(two, 8);
    let (far, ..) = connect(&b.data(two, &format!("c {FAR}\r")));
    b.input(Input::Up { link: far });
    b.room(one, 8);
    let a = b.data(one, "t dl2abc hello\r");
    assert_eq!(text(&a, one), "*** DL2ABC is not at the prompt\r\r=>");
    assert_eq!((text(&a, two), text(&a, far)), (String::new(), String::new()));
}

/// One that takes nothing does not fill the memory.
#[test]
fn lines_for_a_visitor_that_takes_none() {
    let mut b = Bed::new(config());
    let (one, two) = (b.visitor(), b.incoming(NET, NODE, "DL2ABC", "").0);
    for _ in 0..100 {
        b.line(one, &format!("t dl2abc {}\r", "x".repeat(900)));
    }
    assert!(b.node.links[&two].out.len() < 2 * QUEUE);
    assert!(b.line(one, "t dl2abc x\r").contains("not at the prompt"));
}

#[test]
fn the_links_of_a_port_are_counted() {
    let mut b = Bed::new(config());
    let v = b.visitor();
    let counts = Counts { i_sent: 200, i_resent: 13, i_received: 90, i_repeated: 4, failures: 2 };
    b.node.count(RADIO, counts);
    b.node.count(Port(99), counts);
    let row = |s: &str| {
        let line = s.split('\r').find(|l| l.starts_with("   1 ")).unwrap().to_string();
        assert!(s.split('\r').all(|l| l.len() <= 78), "{s}");
        line[34..].split_whitespace().map(String::from).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(row(&b.line(v, "p *\r")), "200 13 93% 90 4 2");
    assert!(b.line(v, "s\r").contains(" 1 connects taken"));
    assert_eq!(b.line(v, "s r\r"), "*** sysop only\r\r=>");
    let (sysop, _) = b.incoming(Port::PROGRAM, NODE, "DL1OWN", "");
    assert_eq!(b.line(sysop, "stat r\r").split("=>").last(), Some(""));
    let stat = b.line(v, "s\r");
    assert!(
        stat.contains(" 0 connects taken") && stat.contains("since 24.12.26 14:05\r"),
        "{stat}"
    );
    assert_eq!(row(&b.line(v, "p *\r")), "0 0 - 0 0 0");
}

/// A tested station with a callsign of its own is a destination only while it is there.
#[test]
fn a_tested_station_is_a_destination() {
    let mut b = with_mailbox("2 DB0MBX-8 9 @");
    let v = b.visitor();
    assert!(b.line(v, "d\r").contains("*** no destinations"));
    let (test, _, calls, _) = connect(&b.wait(3000));
    assert_eq!(calls, "DB0NOD>DB0MBX-8");
    b.wait(300);
    b.input(Input::Up { link: test });
    b.input(Input::Down { link: test, reason: Reason::Normal });
    let d = b.line(v, "d db0mbx\r");
    assert!(d.contains("DB0MBX") && d.contains("(8-9)") || d.contains("8-9"), "{d}");
    // other settings do not forget what is known
    let c = Config { timeout: 5, ..b.node.config().clone() };
    b.node.set_config(c);
    b.wait(1);
    assert!(b.line(v, "l\r").contains("3/-     up"));

    let (test, ..) = connect(&b.wait(180_000));
    b.input(Input::Down { link: test, reason: Reason::LinkFailure });
    assert!(b.line(v, "d\r").contains("*** no destinations"));
    assert_eq!(b.line(v, "c db0mbx-8\r"), "*** failure with DB0MBX-8\r\r=>");
    let (link, a) = b.incoming(RADIO, "DB0MBX-8", "DL9ZZZ", "DB0NOD*");
    assert_eq!(a, [Action::Refuse { link }]);
    // on a port of one's choice all the same
    assert_eq!(connect(&b.data(v, "c 2:db0mbx-8\r")).1, NET);

    // not in the settings any more: nothing is tested
    let c = Config { links: Vec::new(), ..b.node.config().clone() };
    b.node.set_config(c);
    assert!(b.wait(600_000).iter().all(|a| !matches!(a, Action::Connect { .. })));
}

/// The mailbox connects itself: through the node, and to it.
#[test]
fn connects_of_a_station_behind_a_call_of_the_node() {
    for (mailbox, digi) in [("DB0NOD-2", "DB0NOD*"), ("DB0NOD", "DB0NOD-1*")] {
        let mut b = with_mailbox(&format!("2 {mailbox} LOCAL"));
        b.hear(RADIO, "DL2ABC", "");
        let (_, a) = b.incoming(NET, "DL2ABC", mailbox, "DB0NOD-3*");
        let (_, port, calls, path) = connect(&a);
        assert_eq!((port, calls), (RADIO, format!("{mailbox}>DL2ABC")));
        assert_eq!(path, digi);
        let (link, a) = b.incoming(NET, "DB0NOD-3", mailbox, "");
        assert_eq!(a[0], Action::Accept { link });
        // on another port that is a frame going round
        let (link, a) = b.incoming(RADIO, "DL2ABC", mailbox, "DB0NOD-3*");
        assert_eq!(a, [Action::Refuse { link }]);
    }
}

/// The node keeps a call for itself; and a station on a port that is gone is none.
#[test]
fn a_station_does_not_take_the_last_call() {
    for line in ["2 DB0NOD-0 LOCAL 3", "9 DB0NOD-2 LOCAL"] {
        let mut b = with_mailbox(line);
        let (link, a) = b.incoming(RADIO, "DB0NOD-2", CALLER, "");
        assert_eq!(a[0], Action::Accept { link }, "{line}");
    }
}

#[test]
fn the_path_of_a_connect_goes_on_behind_the_node() {
    let mut b = Bed::new(config());
    b.hear(NET, "DB0ZZZ", "");
    // DG1FAZ-1 > DB0TST via DB0AAA* DB0BBB* DB0NOD DB0ZZZ
    let (_, a) = b.incoming(RADIO, FAR, CALLER, "DB0ZZZ* DB0NOD* DB0BBB DB0AAA");
    let (_, port, _, path) = connect(&a);
    assert_eq!((port, path.as_str()), (NET, "DB0AAA* DB0NOD* DB0ZZZ"), "entry, node, the rest");
    // a number is a port of the node
    let (_, a) = b.incoming(RADIO, "DL5XYZ", CALLER, "2* DB0NOD*");
    let (_, port, _, path) = connect(&a);
    assert_eq!((port, path.as_str()), (NET, "DB0NOD*"));
}

#[test]
fn a_station_heard_over_a_digipeater_too_is_still_reached() {
    let mut b = Bed::new(config());
    b.hear(RADIO, "DL2ABC", "DB0AAA");
    // the digipeater repeats the frame
    b.hear(RADIO, "DL2ABC", "DB0AAA*");
    let (_, a) = b.incoming(NET, "DL2ABC", FAR, "DB0NOD*");
    let (_, port, _, path) = connect(&a);
    assert_eq!((port, path.as_str()), (RADIO, "DB0NOD*"));
    // on the port it has been heard on itself, not on one a digipeater has brought it to
    b.hear(NET, "DL2ABC", "DB0ZZZ*");
    let (_, a) = b.incoming(NET, "DL2ABC", FAR, "DB0NOD*");
    assert_eq!(connect(&a).1, RADIO);
    // on the last one of two
    b.ms += 1000;
    b.hear(NET, "DL2ABC", "");
    b.ms += 1000;
    b.hear(RADIO, "DL2ABC", "DB0AAA*");
    let (_, a) = b.incoming(RADIO, "DL2ABC", CALLER, "DB0NOD*");
    assert_eq!(connect(&a).1, NET);
    // never itself: there is no way
    b.hear(RADIO, "DL3ABC", "DB0AAA*");
    let (link, a) = b.incoming(NET, "DL3ABC", FAR, "DB0NOD*");
    assert_eq!(a, [Action::Refuse { link }]);
}

#[test]
fn a_connect_that_fails_is_refused() {
    for reason in [Reason::Busy, Reason::LinkFailure] {
        let mut b = Bed::new(config());
        let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
        let (far, ..) = connect(&a);
        let a = b.input(Input::Down { link: far, reason });
        assert_eq!(a, [Action::Refuse { link: near }]);
        assert!(b.node.links.is_empty());
    }
}

#[test]
fn connects_nobody_can_take() {
    let mut b = Bed::new(config());
    for (my, peer, back) in [
        // not heard, and more than one port
        ("DL9ZZZ", CALLER, "DB0NOD*"),
        // no such port
        ("DB0TST", CALLER, "5* DB0NOD*"),
        // has been here before
        ("DB0TST", CALLER, "DB0NOD* DB0AAA DB0NOD-1"),
        // under the node's own call
        ("DB0TST", "DB0NOD-1", "DB0NOD*"),
    ] {
        let (link, a) = b.incoming(RADIO, my, peer, back);
        assert_eq!(a, [Action::Refuse { link }], "{my} {back}");
    }
    // back to where it comes from
    b.hear(RADIO, "DB0AAA", "");
    let (link, a) = b.incoming(RADIO, "DL9ZZZ", CALLER, "DB0AAA* DB0NOD* DB0AAA");
    assert_eq!(a, [Action::Refuse { link }]);
    // the caller itself on the same port may be reached, though
    b.hear(RADIO, "DL2ABC", "");
    let (_, a) = b.incoming(RADIO, "DL2ABC", CALLER, "DB0NOD*");
    assert_eq!(connect(&a).1, RADIO);
}

#[test]
fn a_lost_link_is_told() {
    let mut b = Bed::new(config());
    let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
    let (far, ..) = connect(&a);
    b.input(Input::Up { link: far });
    b.data(far, "last words");
    let a = b.input(Input::Down { link: far, reason: Reason::LinkFailure });
    // what the caller sends now would reach nobody
    assert_eq!(a, [Action::SetRoom { link: near, frames: 0 }], "waits for room");
    assert!(b.data(near, "too late").is_empty());
    let a = b.room(near, 8);
    assert_eq!(text(&a, near), "last words\r*** DB0NOD: Link failure with DB0TST\r");
    assert_eq!(a.last(), Some(&Action::Disconnect { link: near, after_data: true }));
}

#[test]
fn a_caller_that_gives_up_ends_the_connect() {
    let mut b = Bed::new(config());
    let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
    let (far, ..) = connect(&a);
    let a = b.input(Input::Down { link: near, reason: Reason::Normal });
    assert_eq!(a, [Action::Disconnect { link: far, after_data: false }]);
    // the answer has crossed with it
    assert!(b.input(Input::Up { link: far }).is_empty());
    assert!(b.input(Input::Down { link: far, reason: Reason::Normal }).is_empty());
    assert!(b.node.links.is_empty());
}

#[test]
fn a_slow_link_holds_the_other() {
    let mut b = Bed::new(config());
    let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
    let (far, ..) = connect(&a);
    b.input(Input::Up { link: far });
    b.room(near, 8);
    b.room(far, 0);
    let mut told = Vec::new();
    for n in 0..QUEUE {
        for a in b.data(near, &n.to_string()) {
            let Action::SetRoom { link, frames } = a else { panic!("{a:?}") };
            assert_eq!(link, near);
            told.push(frames);
        }
    }
    assert_eq!(told, [7, 6, 5, 4, 3, 2, 1, 0]);
    let a = b.room(far, 3);
    assert_eq!(text(&a, far), "012");
    assert_eq!(a.last(), Some(&Action::SetRoom { link: near, frames: 3 }));
    let a = b.room(far, 8);
    assert_eq!(text(&a, far), "34567");
    assert_eq!(a.last(), Some(&Action::SetRoom { link: near, frames: 8 }));
}

/// A station that is never ready to receive does not keep its link for ever once the caller has
/// gone.
#[test]
fn a_link_that_takes_nothing_ends_without_its_data() {
    for sent in [false, true] {
        let mut b = Bed::new(config());
        let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
        let (far, ..) = connect(&a);
        b.input(Input::Up { link: far });
        b.room(near, 8);
        b.room(far, if sent { 8 } else { 0 });
        b.data(near, "1");
        let a = b.input(Input::Down { link: near, reason: Reason::Normal });
        let end = |after_data| Action::Disconnect { link: far, after_data };
        // the core has the data, or the node still
        assert_eq!(a.contains(&end(true)), sent);
        assert!(b.wait(LINGER - 1000).is_empty());
        // it has taken something: again as long
        assert!(b.room(far, if sent { 7 } else { 0 }).is_empty());
        assert_eq!(b.node.poll(b.now()), Some(b.ms + LINGER));
        assert!(b.wait(LINGER - 1000).is_empty());
        assert_eq!(b.wait(1000), [end(false)]);
        assert!(b.wait(LINGER).is_empty(), "once");
        b.input(Input::Down { link: far, reason: Reason::Normal });
        assert!(b.node.links.is_empty());
    }
}

/// The sysop can end one before.
#[test]
fn a_link_that_is_ending_can_be_ended_at_once() {
    let mut b = Bed::new(config());
    let link = b.visitor();
    b.room(link, 0);
    b.data(link, "q\r");
    b.room(link, 8);
    assert!(b.node.links[&link].ended);
    assert!(b.node.disconnect(b.now(), link.0));
    assert_eq!(b.node.take_actions(), [Action::Disconnect { link, after_data: false }]);
    assert!(b.node.disconnect(b.now(), link.0));
    assert!(b.node.take_actions().is_empty());
}

#[test]
fn a_link_set_up_again_ends_the_pair() {
    let mut b = Bed::new(config());
    let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
    let (far, ..) = connect(&a);
    b.input(Input::Up { link: far });
    let a = b.input(Input::Reset { link: near });
    let end = |link| Action::Disconnect { link, after_data: false };
    assert_eq!(a, [end(far), end(near)]);
}

/// An empty line ends an answer that is still going out.
#[test]
fn an_empty_line_ends_an_answer() {
    let mut b = Bed::new(config());
    let link = b.visitor();
    b.input(Input::Room { link, frames: 0, most: 8 });
    assert_eq!(text(&b.data(link, "h\r"), link), "", "the link takes nothing");
    assert_eq!(text(&b.data(link, "\r"), link), "");
    assert_eq!(text(&b.room(link, 8), link), "\r\r=>", "the help has gone");
    assert_eq!(b.line(link, "\r"), "\r=>");
}

/// What a visitor sets for the screen holds at the prompt, and is kept with the convers.
#[test]
fn the_screen_of_a_visitor() {
    let mut b = Bed::new(config());
    let one = b.visitor();
    assert_eq!(b.line(one, "width\r"), "*** width: 80 columns\r\r=>");
    assert_eq!(b.line(one, "/width 40\r"), "*** width: 40 columns\r\r=>");
    assert_eq!(b.line(one, "width x\r"), "*** width: 40 columns\r\r=>");
    let help = b.line(one, "h find\r");
    assert!(help.split('\r').all(|l| l.len() <= 38), "{help}");
    assert!(help.contains("\rFind call [digipeaters]      without\rSSID any SSID of the call\r"));
    assert_eq!(
        b.line(one, "charset utf8\r"),
        "*** charset: utf8 (of iso, ibm, utf8,\rascii)\r\r=>"
    );
    let set = b.line(one, "set\r");
    assert!(set.starts_with("\r*** width: 40 columns\r*** charset: utf8 "), "{set}");
    let kept = b.node.take_convers_profiles().unwrap();
    assert_eq!(
        (kept[0].call.as_str(), kept[0].width, kept[0].charset.as_str()),
        ("dg1faz", 40, "utf8")
    );

    // a line of somebody else comes in the characters of this screen
    let (two, _) = b.incoming(RADIO, NODE, "DL1XYZ", "");
    b.room(two, 8);
    b.room(one, 8);
    let data = b"t dg1faz Gr\xFC\xDFe\r".to_vec();
    let a = b.input(Input::Data { link: two, pid: PID_TEXT, data });
    assert_eq!(text(&a, one), "\r\r*** talk from DL1XYZ: Grüße\r\r=>");
    assert_eq!(text(&a, two), "*** sent to 1 station\r\r=>");
}

#[test]
fn the_prompt() {
    let greeting = b"Welcome\r".to_vec();
    let mut b = Bed::new(Config { greeting, info: b"JO40".to_vec(), ..config() });
    let (link, a) = b.incoming(RADIO, "DB0NOD-1", CALLER, "DB0AAA");
    assert_eq!(a[0], Action::Accept { link });
    let a = b.room(link, 8);
    assert_eq!(text(&a, link), "PaxNet 4.0.1 Welcome\r\r=>");
    // the answers of a line go out in as few frames as they fit into
    assert_eq!(a.iter().filter(|a| matches!(a, Action::Send { .. })).count(), 1);

    assert_eq!(b.line(link, "i\r"), "JO40\r\r=>");
    assert_eq!(b.line(link, "a\r"), "*** no text\r\r=>");
    assert_eq!(b.line(link, "my\r"), "DB0NOD DB0NOD-1\r\r=>");
    assert_eq!(b.line(link, "ver"), "", "no end of the line yet");
    assert_eq!(b.line(link, "sion\r\n"), "PaxNet 4.0.1\r\r=>");
    let about = b"4.0.1 Linux x64\r1996-2026\rhttps://paxon.app".to_vec();
    b.node.set_config(Config { about, ..b.node.config().clone() });
    assert_eq!(b.line(link, "v\r"), "\rPaxNet 4.0.1 Linux x64\r1996-2026\rhttps://paxon.app\r\r=>");
    assert_eq!(b.line(link, "\r"), "\r=>");
    assert!(b.line(link, "xyzzy\r").starts_with("*** unknown command"));
    assert!(b.line(link, "h\r").contains("MHeard"));
    let a = b.data(link, "q\r");
    assert_eq!(text(&a, link), "73 de DB0NOD\r");
    assert_eq!(a.last(), Some(&Action::Disconnect { link, after_data: true }));
    assert!(b.data(link, "i\r").is_empty(), "nothing after the end");

    // without a text of the sysop
    let mut b = Bed::new(config());
    let (link, _) = b.incoming(RADIO, "DB0NOD-1", CALLER, "DB0AAA");
    let a = b.room(link, 8);
    assert_eq!(text(&a, link), "PaxNet 4.0.1 \r\r=>");
}

#[test]
fn lists() {
    let beacons = vec![Beacon::parse(b"30 1 QST DB0AAA :Hello").unwrap()];
    let mut b = Bed::new(Config { beacons, ..config() });
    b.hear(RADIO, "DL2ABC-7", "DB0AAA* DB0BBB");
    let v = b.visitor();
    let mh = b.line(v, "mh\r");
    let lines: Vec<&str> = mh.trim_start_matches('\r').split('\r').collect();
    assert_eq!(lines[1], "   1 DL2ABC-7  DB0AAA    24.12.26 14:05      1      30");
    assert!(lines[2].starts_with("   1 DB0AAA              24.12."), "{mh}");
    assert!(lines[3].starts_with("   2 DB0TST"), "{mh}");
    assert_eq!(b.line(v, "mh 2\r").matches("24.12.").count(), 1);
    assert_eq!(b.line(v, "mh db0*\r").matches("24.12.").count(), 2);
    assert_eq!(b.line(v, "mh dl2abc-7\r").matches("24.12.").count(), 1);
    assert!(b.line(v, "mh 9\r").starts_with("*** no such port"));

    assert!(b.line(v, "b\r").contains("   1   30 QST DB0AAA: Hello\r"));
    b.incoming(RADIO, FAR, "DL3XYZ", "DB0NOD*");
    let users = b.line(v, "u\r");
    assert!(users.contains("   1 DG1FAZ-1      0m  prompt\r"), "{users}");
    assert!(users.contains("   1 DL3XYZ        0m  2:DB0TST (setup)\r"), "{users}");
    let ports = b.line(v, "p\r");
    assert!(ports.contains("   1 430 MHz "), "{ports}");
    let stat = b.line(v, "s\r");
    assert!(stat.contains("1 at the prompt, 1 passing through, 1 connects taken"), "{stat}");
}

#[test]
fn onwards_from_the_prompt_and_back() {
    let mut b = Bed::new(config());
    let v = b.visitor();
    // what comes together with the line is for the station
    let a = b.data(v, "c db0tst\rhelp\r");
    assert_eq!(text(&a, v), "link setup...\r");
    let (far, port, calls, path) = connect(&a);
    assert_eq!((port, calls.as_str(), path.as_str()), (NET, "DG1FAZ-1>DB0TST", "DB0NOD*"));
    let a = b.input(Input::Up { link: far });
    assert_eq!(text(&a, v), "*** connected to DB0TST\r");
    assert_eq!(text(&b.room(far, 8), far), "help\r");
    // commands are the station's now
    assert_eq!(text(&b.data(v, "q\r"), far), "q\r");
    assert_eq!(text(&b.data(far, "bye\r"), v), "bye\r");
    let a = b.input(Input::Down { link: far, reason: Reason::Normal });
    assert_eq!(text(&a, v), "\r*** reconnected to DB0NOD\r\r=>");
    assert!(b.line(v, "my\r").starts_with("DB0NOD"));

    let (far, ..) = connect(&b.data(v, "c 2:DL9ZZZ via DB0ZZZ\r"));
    b.input(Input::Up { link: far });
    let a = b.input(Input::Down { link: far, reason: Reason::LinkFailure });
    let lost = "\r*** DB0NOD: Link failure with DB0ZZZ\r*** reconnected to DB0NOD\r\r=>";
    assert_eq!(text(&a, v), lost);

    // the visitor goes: the station gets what is on its way
    let (far, ..) = connect(&b.data(v, "c db0tst\r"));
    b.input(Input::Up { link: far });
    b.data(v, "last\r");
    let a = b.input(Input::Down { link: v, reason: Reason::Normal });
    assert_eq!(a, [Action::SetRoom { link: far, frames: 0 }]);
    let a = b.room(far, 8);
    assert_eq!(text(&a, far), "last\r");
    assert_eq!(a.last(), Some(&Action::Disconnect { link: far, after_data: true }));
}

/// "C -12" is the callsign of the node with this SSID: a station beside it, or behind one of its
/// calls.
/// The sysop's own commands: they go before a shortened one, connect as CONNECT does and lead
/// back to the prompt.
#[test]
fn the_sysops_own_commands() {
    let commands = ["M DB0TST", "DXC 2:DB0TST-6 DB0DIG", "CLUSTER DB0NOD"];
    let commands = commands.map(|l| OwnCommand::parse(l).unwrap()).to_vec();
    let mut b = Bed::new(Config { commands, ..config() });
    let l = b.visitor();
    // (what follows the word does not count)
    b.room(l, 8);
    let a = b.data(l, "m x\r");
    assert_eq!(text(&a, l), "link setup...\r");
    let (far, port, calls, _) = connect(&a);
    assert_eq!((port, calls.as_str()), (NET, "DG1FAZ-1>DB0TST"));
    b.input(Input::Up { link: far });
    let a = b.input(Input::Down { link: far, reason: Reason::Normal });
    assert_eq!(text(&a, l), "\r*** reconnected to DB0NOD\r\r=>");
    // shortened, on a port and over a digipeater
    b.room(l, 8);
    let (far, port, calls, path) = connect(&b.data(l, "dx\r"));
    assert_eq!((port, calls.as_str()), (NET, "DG1FAZ-1>DB0TST-6"));
    assert!(path.ends_with("DB0DIG"), "{path}");
    b.input(Input::Down { link: far, reason: Reason::Busy });
    // the node's own ones stay
    assert_eq!(b.line(l, "my\r"), "DB0NOD DB0NOD-1\r\r=>");
    assert!(b.line(l, "d\r").contains("*** no destinations"));
    assert_eq!(b.line(l, "cl\r"), "*** loop detected\r\r=>");
    let help = b.line(l, "h\r");
    assert!(
        help.contains("\rDXC                          connect to 2:DB0TST-6 DB0DIG\r"),
        "{help}"
    );
}

/// HELP with a command: also shortened, for the sysop's own ones, and whatever the sysop has
/// written for HELP alone.
#[test]
fn help_for_a_command() {
    let commands = ["M DB0TST", "DXC 2:DB0TST-6 DB0DIG"];
    let commands = commands.map(|l| OwnCommand::parse(l).unwrap()).to_vec();
    let help = b"Ask the sysop\r".to_vec();
    let mut b = Bed::new(Config { commands, help, ..config() });
    let v = b.visitor();
    b.room(v, 8);
    let ask = |b: &mut Bed, link, line: &str| {
        let t = b.line(link, &format!("{line}\r"));
        b.room(link, 8);
        t
    };
    assert_eq!(ask(&mut b, v, "help"), "Ask the sysop\r\r=>");
    for line in ["help find", "h f", "? FIND now"] {
        let t = ask(&mut b, v, line);
        assert!(t.starts_with("\rFIND, short F\rFind call [digipeaters] "), "{line}: {t}");
        assert!(t.ends_with(".\r\r=>"), "{line}: {t}");
    }
    // every word there is, and the shortest one: M is taken by the sysop
    assert!(ask(&mut b, v, "h a").starts_with("\rAKTUELL or ACTUAL, short A\r"));
    assert!(ask(&mut b, v, "h my").starts_with("\rMYCALL, short MY\r"));
    assert_eq!(ask(&mut b, v, "h m"), "M                            connect to DB0TST\r\r=>");
    assert!(ask(&mut b, v, "h dx").starts_with("DXC  "));
    assert_eq!(ask(&mut b, v, "h xyzzy"), "*** unknown command XYZZY, H for help\r\r=>");
    // what is the sysop's is told to the sysop
    assert_eq!(ask(&mut b, v, "h write"), "*** sysop only\r\r=>");
    let links = ask(&mut b, v, "h l");
    assert!(links.contains("Cost") && !links.contains("Sysop:"), "{links}");
    let (own, _) = b.incoming(Port::PROGRAM, NODE, "DL1OWN", "");
    b.room(own, 8);
    assert!(ask(&mut b, own, "h write").contains("/EX"));
    let links = ask(&mut b, own, "h l");
    assert!(links.contains("Sysop:\rL port call") && links.contains("on trial"), "{links}");
    assert!(ask(&mut b, own, "h tr").starts_with("\rMONITOR or TRACE, short TR\r"));
}

#[test]
fn an_ssid_alone_is_one_of_the_node() {
    let mut b = Bed::new(config());
    b.hear(NET, "DB0NOD-12", "");
    let v = b.visitor();
    for (line, to, path) in [
        ("c -12\r", "DB0NOD-12", "DB0NOD*"),
        ("c 2:-11\r", "DB0NOD-11", "DB0NOD*"),
        ("c -11 2\r", "DB0NOD-11", "DB0NOD*"),
        ("c -11 via db0tst\r", "DB0NOD-11", "DB0NOD* DB0TST"),
    ] {
        let (far, port, calls, over) = connect(&b.data(v, line));
        assert_eq!((port, calls), (NET, format!("DG1FAZ-1>{to}")), "{line}");
        assert_eq!(over, path, "{line}");
        b.input(Input::Down { link: far, reason: Reason::Busy });
    }

    let mut b = with_mailbox("2 DB0NOD-2 LOCAL");
    let v = b.visitor();
    let (_, port, calls, _) = connect(&b.data(v, "c -2\r"));
    assert_eq!((port, calls.as_str()), (NET, "DG1FAZ-1>DB0NOD-2"));
}

#[test]
fn connects_from_the_prompt_that_fail() {
    let mut b = Bed::new(config());
    let v = b.visitor();
    for (line, answer) in [
        ("c", "*** usage: CONNECT [port:]call [digipeaters]\r"),
        ("c 1:", "*** usage: CONNECT [port:]call [digipeaters]\r"),
        ("c x:db0tst", "*** no such port\r"),
        ("c 9:db0tst", "*** can't route\r"),
        ("c dl9zzz", "*** can't route\r"),
        ("c db0tst-99", "*** invalid callsign or too many digis\r"),
        ("c 2:a b1 b2 b3 b4 b5 b6 b7", "*** too many digis\r"),
        ("c db0nod-1", "*** loop detected\r"),
        ("c -1", "*** loop detected\r"),
        ("c -9", "*** can't route\r"),
        ("c -16", "*** invalid callsign or too many digis\r"),
        ("c -", "*** invalid callsign or too many digis\r"),
        ("c dg1faz-1", "*** loop detected\r"),
        ("c 2:db0tst db0nod", "*** loop detected\r"),
    ] {
        assert_eq!(b.line(v, &format!("{line}\r")), format!("{answer}\r=>"), "{line}");
    }
    for (reason, answer) in [
        (Reason::Busy, "*** busy from DB0TST\r\r=>"),
        (Reason::LinkFailure, "*** failure with DB0TST\r\r=>"),
    ] {
        let (far, ..) = connect(&b.data(v, "c db0tst\rtyped ahead\r"));
        assert_eq!(text(&b.input(Input::Down { link: far, reason }), v), answer);
    }
}

/// Whatever a visitor types during the link setup gives the connect up, and is no command.
#[test]
fn a_connect_is_given_up() {
    let mut b = Bed::new(config());
    let v = b.visitor();
    for connects in ["c db0tst\r", "c db0tst\r\n", "c db0tst\rfor the station\r"] {
        for typed in ["\r", "\n", "\r\n", " \r", "q\r", "q"] {
            let (far, ..) = connect(&b.data(v, connects));
            let a = b.data(v, typed);
            assert!(a.contains(&Action::Disconnect { link: far, after_data: false }), "{a:?}");
            assert_eq!(text(&a, v), "\r*** reconnected to DB0NOD\r\r=>", "{typed:?}");
            // its answer comes too late
            assert_eq!(text(&b.input(Input::Up { link: far }), v), "");
            assert!(b.input(Input::Down { link: far, reason: Reason::Normal }).is_empty());
            assert!(b.line(v, "my\r").starts_with("DB0NOD"));
        }
    }
}

#[test]
fn the_program_as_a_port() {
    let mut b = Bed::new(config());
    // its operator to the prompt, and through the node
    let (link, a) = b.incoming(Port::PROGRAM, NODE, "DL1OWN", "");
    assert_eq!(a[0], Action::Accept { link });
    let (_, a) = b.incoming(Port::PROGRAM, FAR, "DL1OWN", "DB0NOD*");
    let (_, port, calls, path) = connect(&a);
    assert_eq!((port, calls.as_str(), path.as_str()), (NET, "DL1OWN>DB0TST", "DB0NOD*"));
    // a station through the node to its call
    let (_, a) = b.incoming(RADIO, "DL1OWN", CALLER, "DB0NOD*");
    let (_, port, calls, _) = connect(&a);
    assert_eq!((port, calls.as_str()), (Port::PROGRAM, "DG1FAZ-1>DL1OWN"));
}

#[test]
fn blocked_stations_and_the_limit() {
    let blocked = ["DL9*", "1:DL8ABC", "DL7* 1"].map(|r| Rule::parse(r).unwrap()).to_vec();
    let mut b = Bed::new(Config { blocked, connects: 2, ..config() });
    let mut taken = |port, peer: &str| {
        let (link, a) = b.incoming(port, NODE, peer, "");
        a[0] == Action::Accept { link }
    };
    assert!(!taken(RADIO, "DL9XYZ-3"));
    assert!(!taken(RADIO, "DL8ABC"));
    assert!(taken(NET, "DL8ABC"), "only on the other port");
    assert!(taken(RADIO, "DL7AAA"));
    assert!(!taken(RADIO, "DL7AAA-1"));
    assert!(taken(RADIO, "DL7BBB"));
    assert!(taken(RADIO, "DG1FAZ") && taken(RADIO, "DG1FAZ-1"));
    assert!(!taken(RADIO, "DG1FAZ-2"));
    assert!(!taken(Port(9), "DG2XXX"), "not a port of the node");
    assert!(taken(Port::PROGRAM, "DL9XYZ"), "the operator always");
}

#[test]
fn an_idle_visitor_is_disconnected() {
    let mut b = Bed::new(Config { timeout: 10, ..config() });
    let v = b.visitor();
    let (own, _) = b.incoming(Port::PROGRAM, NODE, "DL1OWN", "");
    let (far, ..) = connect(&b.data(v, "c db0tst\r"));
    b.input(Input::Up { link: far });
    b.ms += 9 * 60_000;
    // what the station sends counts, too
    b.data(far, "still here\r");
    assert!(b.wait(9 * 60_000).is_empty());
    assert_eq!(b.node.poll(b.now()), Some(19 * 60_000));
    let a = b.wait(60_000);
    assert_eq!(text(&a, v), "\r*** timeout\r");
    assert!(a.contains(&Action::Disconnect { link: far, after_data: false }));
    assert_eq!(a.last(), Some(&Action::Disconnect { link: v, after_data: true }));
    assert!(!b.node.links[&own].ending, "not the operator");
}

/// The answer names the digipeater the station is at. Two calls let FlexNet take the port of the
/// SSID, the others the one it has heard the station on. Everybody sees the ways.
#[test]
fn the_digipeater_of_a_station_found() {
    let ways = |lines: &[&str]| lines.iter().map(|l| Way::parse(l).unwrap()).collect();
    let mut b = Bed::new(Config { search: ways(&["2 DB0XFR-7", "2 DB0XFR DB0ZZR"]), ..config() });
    let v = b.visitor();
    assert_eq!(b.line(v, "sets\r"), "\r2 DB0XFR-7\r2 DB0XFR DB0ZZR\r\r=>");
    let texts = |a: &[Action]| -> Vec<String> {
        let info = |a: &Action| match a {
            Action::SendFrame { frame, .. } => Frame::decode(frame).map(|f| f.info),
            _ => None,
        };
        a.iter().filter_map(info).map(|i| String::from_utf8(i).unwrap()).collect()
    };
    let mut sent = texts(&b.data(v, "f dl7qqq\r"));
    for _ in 0..3 {
        sent.extend(texts(&b.wait(10_000)));
    }
    let twice = |s: &str| vec![s.to_string(); 4];
    assert_eq!(sent, [twice("FlexNet-Search"), twice("PaxNet-Search")].concat());
    let dm = Frame {
        src: call("DL7QQQ"),
        dest: call("DB0NOD"),
        via: via("DB0ZZR* DB0XFR*"),
        control: Control::U(Unnumbered::Dm),
        v2: true,
        ..Frame::default()
    };
    let a = b.input(Input::Heard { port: NET, frame: dm });
    assert_eq!(text(&a, v), "\r\r*** DL7QQQ found on port 2 via DB0ZZR\r\r=>");

    let mut b = Bed::new(config());
    let v = b.visitor();
    assert_eq!(b.line(v, "setsearch\r"), "*** ports with users: 1 2\r\r=>");
}

/// Who has gone into the convers meanwhile, or writes a text, gets the answer without a prompt.
#[test]
fn an_answer_that_comes_later() {
    let mut b = Bed::new(config());
    let (v, sysop) = (b.visitor(), b.incoming(Port::PROGRAM, NODE, "DL1OWN", "").0);
    b.line(v, "find dl7qqq\r");
    b.line(v, "convers 5\r");
    b.line(sysop, "sysop\r");
    b.line(sysop, "find dl7qqq\r");
    b.line(sysop, "write i\r");
    for link in [v, sysop] {
        b.room(link, 1000);
    }
    let a = b.wait(40_000);
    for link in [v, sysop] {
        assert_eq!(text(&a, link).trim_start_matches('\r'), "*** DL7QQQ not found\r\r");
    }
}

/// The search of another node for a station that has not been heard goes out on the other ports
/// with users, once whatever ways it comes; other frames go back where they came from.
#[test]
fn a_search_to_pass_on() {
    let mut c = config();
    let more = |n, users| PortConfig { port: Port(n), number: n, users, ..PortConfig::default() };
    c.ports.extend([more(8, true), more(9, false)]);
    let mut b = Bed::new(c);
    let ui = |text: &str, dest: &str, path: &str, pf| {
        let control = Control::U(Unnumbered::Ui);
        let (src, dest, via) = (call("DB0AAA"), call(dest), via(path));
        let info = text.into();
        Frame { src, dest, via, control, v2: true, cmd: true, pf, info, ..Frame::default() }
            .encode()
    };
    let ports = |b: &mut Bed, port, frame| -> Vec<Port> {
        let a = b.input(Input::Digipeat { port, frame });
        let port = |a: &Action| match a {
            Action::SendFrame { port, .. } => *port,
            _ => panic!("{a:?}"),
        };
        a.iter().map(port).collect()
    };
    const SEARCH: &str = "FlexNet-Search";
    let search = |dest| ui(SEARCH, dest, "DB0NOD*", true);
    assert_eq!(ports(&mut b, NET, search("DL7QQQ")), [RADIO, Port(8)]);
    // the same over another way, and its repetition
    assert_eq!(ports(&mut b, Port(8), search("DL7QQQ")), []);
    b.wait(10_000);
    assert_eq!(ports(&mut b, NET, search("DL7QQQ")), [RADIO, Port(8)]);
    // a station that has been heard, a frame that is no search or has further to go
    assert_eq!(ports(&mut b, RADIO, search(FAR)), [NET]);
    assert_eq!(ports(&mut b, NET, ui("hello", "DL7QQQ", "DB0NOD*", true)), [NET]);
    assert_eq!(ports(&mut b, NET, ui(SEARCH, "DL7QQQ", "DB0NOD*", false)), [NET]);
    assert_eq!(ports(&mut b, NET, ui(SEARCH, "DL7QQQ", "DB0NOD* DB0QQQ", true)), [NET]);
}

/// The names of the ports in letters every terminal shows, and lines of less than 80 characters.
#[test]
fn the_ports() {
    let mut c = config();
    c.ports[0].kind = "Soundmodem".into();
    c.ports[0].name = "Höhenstraße 70 cm, Süd".into();
    c.ports[1].kind = "AXUDP".into();
    c.ports[1].name = "HAMNET: OE9XXX".into();
    let mut b = Bed::new(c);
    let v = b.visitor();
    let t = b.line(v, "p\r");
    let lines: Vec<&str> = t.trim_start_matches('\r').split('\r').collect();
    assert!(lines[0].starts_with("Port Name                 Type     Links  RX frames"), "{t}");
    assert!(lines[1].starts_with("   1 Hoehenstrasse 70 cm, Soundmod     1 "), "{t}");
    assert!(lines[2].starts_with("   2 HAMNET: OE9XXX       AXUDP        0 "), "{t}");
    assert!(lines.iter().all(|l| l.len() <= 78), "{t}");
}

#[test]
fn frames_to_repeat() {
    let blocked = vec![Rule::parse("DL9*").unwrap()];
    let mut b = Bed::new(Config { blocked, ..config() });
    let ui = |src: &str, path: &str, dama| {
        let (src, dest) = (call(src), call(FAR));
        let control = Control::U(Unnumbered::Ui);
        Frame { src, dest, via: via(path), control, v2: true, dama, ..Frame::default() }.encode()
    };
    let mut repeat = |frame| {
        let mut a = b.input(Input::Digipeat { port: RADIO, frame });
        assert!(a.len() < 2);
        a.pop()
    };
    let plain = ui(CALLER, "DB0NOD*", false);
    let out = |port, frame: &[u8]| Some(Action::SendFrame { port, frame: frame.to_vec() });
    assert_eq!(repeat(plain.clone()), out(NET, &plain), "where the destination is");
    // the mark of a DAMA master stays on its port
    assert_eq!(repeat(ui(CALLER, "DB0NOD*", true)), out(NET, &plain));
    let unknown = ui(CALLER, "DB0NOD* DB0QQQ", true);
    assert_eq!(repeat(unknown.clone()), out(RADIO, &unknown));
    assert_eq!(repeat(ui("DL9XYZ", "DB0NOD*", false)), None);
    assert_eq!(repeat(ui(CALLER, "DB0NOD* DB0AAA* DB0NOD-1*", false)), None, "in circles");
}

/// A frame takes the way of a connect: a number is a port, and a neighbour of the settings is
/// reached on its port while its link is down.
#[test]
fn frames_to_repeat_by_port_and_neighbour() {
    let mut c = config();
    c.links = vec![LinkConfig::parse("2 DB0NBR").unwrap()];
    c.links.push(LinkConfig::parse("2 DB0FAR DB0MID").unwrap());
    let mut b = Bed { node: Node::new(c, 1), ms: 0 };
    b.wait(1);
    let ui = |path: &str| {
        let control = Control::U(Unnumbered::Ui);
        let (src, dest, info) = (call(CALLER), call("DL7QQQ"), b"hello".to_vec());
        Frame { src, dest, via: via(path), control, v2: true, cmd: true, info, ..Frame::default() }
            .encode()
    };
    for (path, to) in [
        ("DB0NOD* 2", Some((NET, "DB0NOD*"))),
        ("DB0NOD* 2 DB0QQQ", Some((NET, "DB0NOD* DB0QQQ"))),
        ("DB0AAA* DB0NOD* 1 DB0QQQ", Some((RADIO, "DB0AAA* DB0NOD* DB0QQQ"))),
        // only the first number counts, and no other port takes the place of one there is not
        ("DB0NOD* 2 1", Some((NET, "DB0NOD* 1"))),
        ("DB0NOD* 5", None),
        ("DB0NOD* DB0NBR", Some((NET, "DB0NOD* DB0NBR"))),
        ("DB0NOD* DB0FAR", Some((NET, "DB0NOD* DB0MID DB0FAR"))),
        ("DB0NOD* DB0QQQ", Some((RADIO, "DB0NOD* DB0QQQ"))),
    ] {
        let a = b.input(Input::Digipeat { port: RADIO, frame: ui(path) });
        let sent = to.map(|(port, path)| Action::SendFrame { port, frame: ui(path) });
        assert_eq!(a, Vec::from_iter(sent), "{path}");
    }
}

/// The node with layer 2 of the second port in the device.
fn with_access(links: &[&str]) -> Bed {
    let mut c = config();
    c.ports[1].access = true;
    (c.ports[1].find, c.ports[1].netrom, c.alias) = (true, true, "NOD".into());
    c.links = links.iter().map(|l| LinkConfig::parse(l).unwrap()).collect();
    Bed::new(c)
}

/// On a port whose layer 2 is in the device the station sees the caller with its SSID turned
/// round and no digipeater; a caller on another port gets its UA after that of the station.
#[test]
fn a_connect_to_an_access_port() {
    let mut b = with_access(&[]);
    let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
    let (far, port, stations, path) = connect(&a);
    assert_eq!((port, stations.as_str(), path.as_str()), (NET, "DG1FAZ-14>DB0TST", ""));
    assert_eq!(b.input(Input::Up { link: far })[0], Action::Accept { link: near });

    // from the prompt over a digipeater
    let mut b = with_access(&[]);
    let v = b.visitor();
    let a = b.data(v, "C 2:DB0TST DB0AAA\r");
    let (_, _, stations, path) = connect(&a);
    assert_eq!((stations.as_str(), path.as_str()), ("DG1FAZ-14>DB0TST", "DB0AAA"));
    // (a station is not called under its own call)
    let mut b = with_access(&[]);
    let v = b.visitor();
    let (_, _, stations, _) = connect(&b.data(v, "C 2:DG1FAZ-14\r"));
    assert_eq!(stations, "DB0NOD>DG1FAZ-14");
}

/// The node takes visitors on such a port, but sends no frames there itself: neither searches
/// nor pings nor what it repeats, no broadcasts, and it has no neighbours there but Locals.
#[test]
fn an_access_port_gets_no_frames() {
    let mut b = with_access(&["2 DB0FLX", "2 DB0NET NETROM", "2 DB0BOX LOCAL 8 @"]);
    let (link, a) = b.incoming(NET, NODE, CALLER, "");
    assert_eq!(a[0], Action::Accept { link });
    b.room(link, 8);
    let known: Vec<String> = b.node.neighbours().iter().map(|n| n.call.to_string()).collect();
    assert_eq!(known, ["DB0BOX"]);
    assert_eq!(b.line(link, "SETSEARCH\r"), "*** ports with users: 1\r\r=>");
    let text = b.line(link, "PARMS *\r");
    assert!(text.contains("access, layer 2 in the device"), "{text}");
    let on_net = |a: &[Action]| {
        a.iter().any(|a| matches!(a, Action::SendFrame { port: NET, .. } | Action::Connect { .. }))
    };
    let a = b.data(link, "FIND DL7QQQ\r");
    assert!(!on_net(&a), "{a:?}");
    for _ in 0..60 {
        let a = b.wait(60_000);
        assert!(!on_net(&a), "{a:?}");
    }
    let frame = Frame {
        src: call("DB0AAA"),
        dest: call(FAR),
        via: via("DB0NOD*"),
        control: Control::U(Unnumbered::Ui),
        v2: true,
        cmd: true,
        ..Frame::default()
    };
    assert_eq!(b.input(Input::Digipeat { port: RADIO, frame: frame.encode() }), []);
}

/// A device that cannot be held: the link ends before its data fills the memory.
#[test]
fn a_flood_ends_the_link() {
    let mut b = with_access(&[]);
    let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
    let (far, ..) = connect(&a);
    b.input(Input::Up { link: far });
    let data = || Input::Data { link: far, pid: PID_TEXT, data: vec![b'x'; 256] };
    for _ in 0..FLOOD {
        assert!(!b.input(data()).iter().any(|a| matches!(a, Action::Disconnect { .. })));
    }
    let end = Action::Disconnect { link: far, after_data: false };
    assert_eq!(b.input(data()), [end]);
    assert_eq!(b.input(data()), []);
    b.input(Input::Down { link: far, reason: Reason::Normal });
    // what has come goes on to the caller
    assert!(matches!(b.room(near, 1)[..], [Action::Send { .. }]));
}
