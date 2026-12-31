//! What a station or another node may send without harm to the others: found in reviews.

use super::*;

fn one(change: impl FnOnce(&mut Config)) -> Node {
    let mut c = node_config("DB0NOD", 2);
    change(&mut c);
    Node::new(c, 7)
}

fn at(ms: u64) -> Clock {
    Clock { ms, wall: jiff::civil::date(2026, 12, 24).at(14, 5, 0, 0), unix: UNIX }
}

/// `peer` connects to the node and may be sent everything; what the node wants then.
fn comes(n: &mut Node, ms: u64, port: u32, peer: &str) -> (LinkId, Vec<Action>) {
    let link = n.new_link();
    let (my, peer) = (call("DB0NOD"), call(peer));
    n.input(at(ms), Input::Incoming { link, port: Port(port), my, peer, via: vec![] });
    let mut a = n.take_actions();
    n.input(at(ms), Input::Room { link, frames: 1000, most: 1000 });
    a.extend(n.take_actions());
    (link, a)
}

fn says(n: &mut Node, ms: u64, link: LinkId, line: &str) -> Vec<Action> {
    let data = line.as_bytes().to_vec();
    n.input(at(ms), Input::Data { link, pid: PID_TEXT, data });
    n.take_actions()
}

fn text(actions: &[Action]) -> String {
    let data = actions.iter().filter_map(|a| match a {
        Action::Send { data, .. } => Some(&data[..]),
        _ => None,
    });
    String::from_utf8_lossy(&data.collect::<Vec<_>>().concat()).into_owned()
}

fn ui(src: &str, dest: &str, pid: u8, info: &[u8]) -> Frame {
    let control = Unnumbered::Ui.into();
    let (src, dest, info) = (call(src), call(dest), info.to_vec());
    Frame { src, dest, control, v2: true, cmd: true, pid, info, ..Frame::default() }
}

fn hears(n: &mut Node, port: u32, f: Frame) {
    n.input(at(500), Input::Heard { port: Port(port), frame: f });
    n.take_actions();
}

fn link_line(line: &str) -> LinkConfig {
    LinkConfig::parse(line).unwrap()
}

#[test]
fn frames_a_circuit_does_not_carry() {
    for (pid, data) in [(0x08, &b"x"[..]), (0xCF, b"x"), (PID_TEXT, b"")] {
        let mut net = netrom_row("NETROM");
        let caller = net.station(0, 3, "DL1AAA");
        net.run(60 * 60_000);
        net.call(caller, "DB0AAA", "");
        assert!(net.line(caller, "c node4", 20_000).contains("DB0DDD"));
        let end = net.stations[caller].link.unwrap();
        for _ in 0..30 {
            net.later(Way2::Data(end, pid, data.to_vec()));
        }
        net.run(60_000);
        assert!(net.line(caller, "my", 60_000).contains("DB0DDD"), "PID {pid:x}");
    }
}

#[test]
fn a_visitor_that_turns_out_to_be_a_node_is_not_held() {
    let mut n = one(|c| {
        c.ports[0].netrom = true;
        c.alias = "NOD".into();
        c.greeting = vec![b'g'; 5000];
    });
    let link = n.new_link();
    let (my, peer) = (call("DB0NOD"), call("DB0NBR"));
    n.input(at(1000), Input::Incoming { link, port: Port(1), my, peer, via: vec![] });
    n.input(at(1000), Input::Room { link, frames: 4, most: 4 });
    let rooms = |a: &[Action]| {
        let room = |a: &Action| match a {
            Action::SetRoom { frames, .. } => Some(*frames),
            _ => None,
        };
        a.iter().filter_map(room).collect::<Vec<_>>()
    };
    assert_eq!(rooms(&n.take_actions()).last(), Some(&0));
    n.input(at(2000), Input::Data { link, pid: 0xCF, data: vec![0; 20] });
    assert_eq!(n.trunks.len(), 1);
    assert_eq!(rooms(&n.take_actions()).last(), Some(&QUEUE));
}

/// A partner of the convers that comes while the greeting is under way.
#[test]
fn a_visitor_that_turns_out_to_be_a_convers_partner_is_not_held() {
    let mut n = one(|c| {
        c.greeting = vec![b'g'; 14 * ax25::MAX_INFO + 10];
        c.convers = vec![crate::ConversLink::parse("DB0NBR").unwrap()];
    });
    let link = n.new_link();
    let (my, peer) = (call("DB0NOD"), call("DB0NBR"));
    n.input(at(1000), Input::Incoming { link, port: Port(1), my, peer, via: vec![] });
    n.input(at(1000), Input::Room { link, frames: 8, most: 8 });
    n.take_actions();
    assert_eq!(n.links[&link].out.len(), 7);
    let room = says(&mut n, 1000, link, "convers\r").into_iter().rev().find_map(|a| match a {
        Action::SetRoom { frames, .. } => Some(frames),
        _ => None,
    });
    assert!(matches!(n.links[&link].role, Role::Relay(_)));
    assert_eq!(room, Some(QUEUE));
}

/// Who is in the convers stays a visitor, and leaves it with the link.
#[test]
fn a_visitor_in_the_convers_is_no_node() {
    let mut n = one(|c| {
        (c.ports[0].netrom, c.ports[0].find) = (true, true);
        c.alias = "NOD".into();
    });
    let (link, _) = comes(&mut n, 1000, 1, "DB0NBR");
    says(&mut n, 1000, link, "convers 5\r");
    for pid in [0xCF, 0xCE] {
        n.input(at(2000), Input::Data { link, pid, data: vec![b'0'; 20] });
        assert_eq!(n.trunks.len(), 0);
    }
    assert!(text(&says(&mut n, 2000, link, "/who\r")).contains("db0nbr"));
    assert_eq!(n.chat.convers.host_of("DB0NBR"), Some("db0nod"));
    leaves(&mut n, 3000, link);
    assert_eq!(n.chat.convers.host_of("DB0NBR"), None);
}

#[test]
fn netrom_added_to_a_link_that_is_up() {
    let mut net = row(&ROW[..2], |i, c| c.alias = format!("NODE{}", i + 1));
    net.run(10 * 60_000);
    // a frame of NET/ROM before the settings know of it
    let link = net.nodes[0].trunks.values().next().unwrap().link;
    net.input(0, Input::Data { link, pid: 0xCF, data: vec![0xFF] });
    for i in 0..2 {
        let mut c = net.nodes[i].config().clone();
        let line = format!("{} {} INP3", c.links[0].port, c.links[0].call);
        c.links.push(link_line(&line));
        net.nodes[i].set_config(c);
        net.due[i] = Some(net.ms);
    }
    net.run(60_000);
    assert!(net.nodes.iter().all(|n| n.trunks.values().all(|t| t.flexnet && t.netrom)));
    assert!(net.nodes[0].netrom.nodes().count() > 0);
}

#[test]
fn an_alias_does_not_take_the_place_of_a_station() {
    let mut n = one(|c| {
        c.ports[0].netrom = true;
        c.alias = "NOD".into();
    });
    hears(&mut n, 1, ui("DB0BAD", "NODES", 0xCF, b"\xFFDL2BBB"));
    let to = |n: &mut Node, from: &str| {
        let (v, _) = comes(n, 1000, 2, from);
        let a = says(n, 1000, v, "c dl2bbb\r");
        a.into_iter().find_map(|a| match a {
            Action::Connect { my, peer, .. } if my == call(from) => Some(peer.to_string()),
            _ => None,
        })
    };
    // (that is a circuit, the link for it one of the node)
    assert_eq!(to(&mut n, "DL1AAA"), None);
    assert_eq!(n.circuits.len(), 1);
    hears(&mut n, 2, ui("DL2BBB", "QST", PID_TEXT, b""));
    assert_eq!(to(&mut n, "DL1AAB").as_deref(), Some("DL2BBB"));
}

/// (X)NET sends its broadcast to the neighbours of its list alone, not to NODES.
#[test]
fn a_broadcast_sent_to_the_node_alone() {
    let mut n = one(|c| {
        c.ports[0].netrom = true;
        c.alias = "NOD".into();
    });
    hears(&mut n, 1, ui("DB0XXX", "DB0YYY", 0xCF, b"\xFFXNOD  "));
    assert_eq!(n.netrom.nodes().count(), 0, "for another node");
    hears(&mut n, 1, ui("DB0XXX", "DB0NOD", 0xCF, b"\xFFXNOD  "));
    let all: Vec<_> = n.netrom.nodes().map(|n| (n.alias, n.call.to_string())).collect();
    assert_eq!(all, [("XNOD".to_string(), "DB0XXX".to_string())]);
}

const PASSWORD: &str = "abcdefghijklmnopqrst";

/// Asks for the password: the places, or None if that is not possible.
fn asks(n: &mut Node, ms: u64, port: u32, who: &str) -> (LinkId, Option<Vec<usize>>) {
    let (v, _) = comes(n, ms, port, who);
    let a = text(&says(n, ms, v, "sysop\r"));
    let places = a.split_once("DB0NOD> ").map(|(_, p)| {
        let line = p.split('\r').next().unwrap();
        line.split(' ').map(|p| p.parse::<usize>().unwrap()).collect()
    });
    (v, places)
}

fn answer(places: &[usize]) -> String {
    places.iter().map(|p| char::from(PASSWORD.as_bytes()[p - 1])).collect()
}

fn leaves(n: &mut Node, ms: u64, link: LinkId) {
    n.input(at(ms), Input::Down { link, reason: Reason::Normal });
    n.take_actions();
}

#[test]
fn the_question_for_the_password() {
    let sysop = |c: &mut Config| c.sysop_password = PASSWORD.into();
    let mut n = one(sysop);
    // all places differ, and nobody gets another question before it is answered
    let (first, places) = asks(&mut n, 1000, 1, "DL1AAA");
    let places = places.unwrap();
    assert_eq!(places.iter().collect::<BTreeSet<_>>().len(), 5);
    for i in 0..300 {
        let (v, p) = asks(&mut n, 1000, 1, &format!("X{i:03}"));
        assert_eq!(p.as_ref(), Some(&places));
        leaves(&mut n, 1000, v);
    }
    // the answer heard from the sysop is of no use to one who had been asked the same
    let (v, _) = asks(&mut n, 1000, 1, "DL9SYS");
    assert!(text(&says(&mut n, 1000, v, &format!("{}\r", answer(&places)))).contains("ok"));
    assert!(!text(&says(&mut n, 1000, first, &format!("{}\r", answer(&places)))).contains("ok"));
    let (_, other) = asks(&mut n, 1000, 1, "DL1AAC");
    assert_ne!(other.as_ref(), Some(&places));

    // a long line holds many guesses
    let mut n = one(sysop);
    let (v, p) = asks(&mut n, 1000, 1, "DL1AAA");
    let long = format!("{:x<80}{}\r", "", answer(&p.unwrap()));
    assert!(!text(&says(&mut n, 1000, v, &long)).contains("ok"));
}

/// The question that waits for an answer names places a shorter password no longer has.
#[test]
fn a_shorter_password_after_a_restart() {
    let mut n = one(|c| c.sysop_password = "x".repeat(60).into());
    let (v, places) = asks(&mut n, 1000, 1, "DL9SYS");
    assert!(places.unwrap().iter().any(|&p| p > PASSWORD.len()));
    leaves(&mut n, 1000, v);
    let config = Config { sysop_password: PASSWORD.into(), ..n.config().clone() };
    let mut n = resume::reread(&n).resume(at(2000), config.clone(), 7, &[]);
    n.take_actions();
    let (v, places) = asks(&mut n, 2000, 1, "DL9SYS");
    let places = places.unwrap();
    // one it still has stays, as nobody gets another one before it is answered
    n = resume::reread(&n).resume(at(3000), config, 7, &[v]);
    n.take_actions();
    let (v, same) = asks(&mut n, 3000, 1, "DL9SYS");
    assert_eq!(same, Some(places.clone()));
    assert!(text(&says(&mut n, 3000, v, &format!("{}\r", answer(&places)))).contains("ok"));
}

#[test]
fn wrong_passwords() {
    let mut n = one(|c| c.sysop_password = PASSWORD.into());
    let wrong = |n: &mut Node, ms: u64, port: u32, who: &str| {
        let (v, p) = asks(n, ms, port, who);
        says(n, ms, v, "wrong\r");
        leaves(n, ms, v);
        p.is_some()
    };
    for _ in 0..3 {
        assert!(wrong(&mut n, 1000, 1, "DL9SYS"));
    }
    // locked on this port only, and for an hour
    assert!(!wrong(&mut n, 1000, 1, "DL9SYS-7"));
    assert!(wrong(&mut n, 1000, 2, "DL9SYS"));
    assert!(wrong(&mut n, 1000 + 3_600_000, 1, "DL9SYS"));
    // other calls do not lead to more and more guesses
    let ms = 10_000_000;
    let asked = (0..500).filter(|i| wrong(&mut n, ms, 1, &format!("X{i:03}"))).count();
    assert_eq!(asked, 60);
}

/// Two sysops who read the frames do not read what brings the other his: it would never end.
#[test]
fn two_sysops_read_the_frames() {
    let mut n = one(|c| c.sysop_password = PASSWORD.into());
    let sysops = [(1, "DL1AAA"), (2, "DL2BBB-3")].map(|(port, who)| {
        let (v, p) = asks(&mut n, 1000, port, who);
        assert!(text(&says(&mut n, 1000, v, &format!("{}\r", answer(&p.unwrap())))).contains("ok"));
        v
    });
    let readers = |n: &mut Node, port: u32, src: &str, dest: &str| -> Vec<LinkId> {
        let mut frame = ui(src, dest, PID_TEXT, b"x");
        frame.control = Control::I { ns: 0, nr: 0 };
        n.input(at(2000), Input::Sent { port: Port(port), frame });
        let link = |a| if let Action::Trace { link, .. } = a { Some(link) } else { None };
        n.take_actions().into_iter().filter_map(link).collect()
    };
    says(&mut n, 1000, sysops[0], "mon\r");
    // (the other one only works at the prompt)
    assert_eq!(readers(&mut n, 2, "DB0NOD", "DL2BBB-3"), [sysops[0]]);
    says(&mut n, 1000, sysops[1], "mon\r");
    assert_eq!(readers(&mut n, 1, "DB0NOD", "DL1AAA"), []);
    assert_eq!(readers(&mut n, 2, "DL2BBB-3", "DB0NOD"), []);
    assert_eq!(readers(&mut n, 2, "DB0NOD", "DL3CCC"), sysops);
    // what the operator reads in the program goes out in no frame, and he sees them all
    let link = n.new_link();
    let (my, peer) = (call("DB0NOD"), call("DL1OWN"));
    n.input(at(1000), Input::Incoming { link, port: Port::PROGRAM, my, peer, via: vec![] });
    says(&mut n, 1000, link, "sysop\rmon\r");
    assert_eq!(readers(&mut n, 1, "DB0NOD", "DL1AAA"), [link]);
    says(&mut n, 1000, sysops[1], "\r");
    assert_eq!(readers(&mut n, 2, "DB0NOD", "DL2BBB-3"), [sysops[0], link]);
}

/// Another node on the channel shows its sysop what it hears: neither his link nor its
/// acknowledgements are shown here, until it carries something else.
#[test]
fn a_sysop_reads_at_another_node() {
    let mut n = one(|c| c.sysop_password = PASSWORD.into());
    let (v, p) = asks(&mut n, 1000, 1, "DL1AAA");
    says(&mut n, 1000, v, &format!("{}\r", answer(&p.unwrap())));
    says(&mut n, 1000, v, "mon\r");
    let mut shown = |src: &str, dest: &str, control: Control, info: &[u8]| {
        let mut frame = ui(src, dest, PID_TEXT, info);
        frame.control = control;
        n.input(at(2000), Input::Heard { port: Port(2), frame });
        n.take_actions().iter().any(|a| matches!(a, Action::Trace { .. }))
    };
    let i = Control::I { ns: 0, nr: 0 };
    let rr = Control::S { kind: ax25::Supervisory::Rr, nr: 1 };
    assert!(shown("DB0ABC", "DL2BBB", i, b"=> "));
    assert!(shown("DL2BBB", "DB0ABC", rr, b""));
    let lines: [&[u8]; 3] = [
        b"[2: DB0NOD > DL1AAA I21^]\r  Hallo\r",
        b" of a frame\r  [1: DB0NOD > DL1AAA I21^]\r",
        b"2:fm DB0NOD to DL1AAA ctl I21^ pid F0\r",
    ];
    for l in lines {
        assert!(!shown("DB0ABC", "DL2BBB", i, l));
        assert!(!shown("DL2BBB", "DB0ABC", rr, b""));
        // (the middle of a long frame)
        assert!(!shown("DB0ABC", "DL2BBB", i, b"text only"));
        assert!(shown("DB0ABC", "DL3CCC", i, b"text only"));
        assert!(shown("DL2BBB", "DB0ABC", Control::U(ax25::Unnumbered::Disc), b""));
        assert!(shown("DB0ABC", "DL2BBB", i, b"=> "));
    }
    assert!(!shown("DB0ABC", "DL2BBB", i, lines[0]));
    let hidden = (0..20).filter(|_| !shown("DB0ABC", "DL2BBB", i, b"a mail\r")).count();
    assert_eq!(hidden, 8);
}

#[test]
fn many_commands_in_one_frame() {
    let mut n = one(|c| c.info = vec![b'i'; 3000]);
    let link = n.new_link();
    let (my, peer) = (call("DB0NOD"), call("DL1AAA"));
    n.input(at(1000), Input::Incoming { link, port: Port(1), my, peer, via: vec![] });
    n.input(at(1000), Input::Room { link, frames: 1, most: 1 });
    n.input(at(1000), Input::Data { link, pid: PID_TEXT, data: b"i\r".repeat(100) });
    assert!(n.links[&link].out.len() < 3 * QUEUE);
    // all are answered in the end
    let mut answers = String::new();
    for i in 0..5000 {
        answers += &text(&n.take_actions());
        n.input(at(1000 + i), Input::Room { link, frames: 1, most: 1 });
        assert!(n.links[&link].out.len() < 3 * QUEUE);
    }
    assert_eq!(answers.matches('i').count(), 300_000);
    assert_eq!(answers.matches("=>").count(), 101);
}

#[test]
fn what_comes_with_a_connect_is_not_lost() {
    let mut n = one(|_| {});
    let (v, _) = comes(&mut n, 1000, 1, "DL1AAA");
    let a = says(&mut n, 1000, v, &format!("c 2:dl2bbb\r{}", "x".repeat(20 * 256)));
    let far = a.iter().find_map(|a| match a {
        Action::Connect { link, .. } => Some(*link),
        _ => None,
    });
    let far = far.unwrap();
    // nothing more until the station has it
    assert!(a.contains(&Action::SetRoom { link: v, frames: 0 }), "{a:?}");
    n.input(at(1000), Input::Up { link: far });
    n.input(at(1000), Input::Room { link: far, frames: 100, most: 100 });
    assert_eq!(text(&n.take_actions()).matches('x').count(), 20 * 256);
}

#[test]
fn a_blocked_station_does_not_come_in_as_a_node() {
    let of = [ui("DB0BAD", "FLXNET", 0xCE, b""), ui("DB0BAD", "NODES", 0xCF, b"\xFFBAD   ")];
    for f in of {
        for named in [false, true] {
            let mut n = one(|c| {
                (c.ports[0].netrom, c.ports[0].find) = (true, true);
                c.alias = "NOD".into();
                c.blocked = vec![Rule::parse("DB0BAD").unwrap()];
                if named {
                    c.links.push(link_line("1 DB0BAD"));
                }
            });
            hears(&mut n, 1, f.clone());
            comes(&mut n, 1000, 1, "DB0BAD");
            assert_eq!(n.trunks.len(), usize::from(named));
        }
    }
}

#[test]
fn a_port_without_users_and_what_neighbours_bring() {
    let digi = |c: &str, repeated| Digi { call: call(c), repeated };
    // the neighbour next to the node, behind a digipeater, and two that are none
    for (line, way, brought) in [
        ("1 DB0NBR", vec!["DB0NBR"], true),
        ("1 DB0NBR DB0DIG", vec!["DB0NBR", "DB0DIG"], true),
        ("1 DB0NBR DB0DIG", vec!["DB0DIG"], false),
        ("1 DB0NBR", vec![], false),
    ] {
        let mut n = one(|c| {
            c.ports[0].users = false;
            c.links.push(link_line(line));
        });
        hears(&mut n, 2, ui("DL2BBB", "QST", PID_TEXT, b""));
        let link = n.new_link();
        let back = way.iter().rev().map(|c| digi(c, false));
        let via = [digi("DB0NOD", true)].into_iter().chain(back).collect();
        let (my, peer) = (call("DL2BBB"), call("DL1AAA"));
        n.input(at(1000), Input::Incoming { link, port: Port(1), my, peer, via });
        let goes_on = |a: &Action| matches!(a, Action::Connect { port: Port(2), .. });
        assert_eq!(n.take_actions().iter().any(goes_on), brought, "{line}, {way:?}");

        let mut f = ui("DL1AAA", "DL2BBB", PID_TEXT, b"x");
        f.via = way.iter().map(|c| digi(c, true)).chain([digi("DB0NOD", true)]).collect();
        n.input(at(1000), Input::Digipeat { port: Port(1), frame: f.encode() });
        let repeats = |a: &Action| matches!(a, Action::SendFrame { port: Port(2), .. });
        assert_eq!(n.take_actions().iter().any(repeats), brought, "{line}, {way:?}");
    }
}

/// A FlexNet neighbour that is up.
fn neighbour(n: &mut Node, port: u32, who: &str) -> LinkId {
    let (link, _) = comes(n, 1000, port, who);
    n.input(at(1000), Input::Data { link, pid: 0xCE, data: b"0?  !\r".to_vec() });
    n.take_actions();
    link
}

fn tells(n: &mut Node, ms: u64, link: LinkId, data: &[u8]) {
    n.input(at(ms), Input::Data { link, pid: 0xCE, data: data.to_vec() });
    n.take_actions();
}

/// A neighbour of FlexNet that sets its link up again is none of NET/ROM for that.
#[test]
fn a_reset_makes_no_neighbour_of_netrom() {
    let mut n = one(|c| {
        c.links = vec![link_line("1 DB0NBR")];
        c.ports[0].netrom = true;
        c.alias = "NOD".into();
    });
    let link = neighbour(&mut n, 1, "DB0NBR");
    let of = Neighbour { port: Port(1), call: call("DB0NBR") };
    assert!(n.flexnet.knows(of) && !n.netrom.knows(of));
    n.input(at(2000), Input::Reset { link });
    assert!(n.flexnet.knows(of) && !n.netrom.knows(of));
    // one of NET/ROM starts anew
    n.input(at(3000), Input::Data { link, pid: 0xCF, data: vec![0; 20] });
    n.input(at(4000), Input::Reset { link });
    assert!(n.netrom.knows(of));
}

#[test]
fn the_narrower_range_of_ssids_goes_first() {
    let mut n = one(|c| c.links = vec![link_line("1 DB0NBR"), link_line("1 DB0NBS")]);
    let (a, b) = (neighbour(&mut n, 1, "DB0NBR"), neighbour(&mut n, 1, "DB0NBS"));
    tells(&mut n, 1100, a, b"3DL1ABC0?2500 \r");
    tells(&mut n, 1100, b, b"3DL1ABC5510 \r");
    let over = |c: &str| n.flexnet.route(call(c)).unwrap().0.call.to_string();
    assert_eq!((over("DL1ABC-5"), over("DL1ABC-4")), ("DB0NBS".into(), "DB0NBR".into()));
}

#[test]
fn a_stranger_does_not_fill_the_table() {
    let mut n = one(|c| {
        c.ports[1].find = true;
        c.links.push(link_line("1 DB0NBR"));
    });
    let known = neighbour(&mut n, 1, "DB0NBR");
    let stranger = neighbour(&mut n, 2, "DL9BAD");
    assert_eq!(n.trunks.len(), 2);
    for i in 0..300 {
        let record = |k| format!("{:<6}001 ", format!("X{:04}", i * 15 + k));
        let f = format!("3{}", (0..15).map(record).collect::<String>());
        tells(&mut n, 1200 + i, stranger, f.as_bytes());
    }
    tells(&mut n, 9000, known, b"3DB0REA0010 \r");
    assert!(n.flexnet.route(call("DB0REA")).is_some());
}

#[test]
fn a_far_station_that_sets_its_link_up_again() {
    let mut net = row(&ROW[..1], |_, _| {});
    let caller = net.station(0, 3, "DL1AAA");
    let far = net.station(0, 3, "DL2BBB");
    net.call(caller, "DB0AAA", "");
    net.line(caller, "c 3:dl2bbb", 5000);
    net.stations[caller].text.clear();
    let Some(End::Node(_, link)) = net.stations[far].link else { panic!() };
    net.input(0, Input::Reset { link });
    net.run(10_000);
    assert!(net.stations[caller].text.contains("*** reconnected to DB0AAA"));
    assert!(net.stations[caller].link.is_some());
}

/// The node finds neighbours on the first port, and `peer` has said that it is one.
fn announced(peer: &str, change: impl FnOnce(&mut Config)) -> Node {
    let mut n = one(|c| {
        c.ports[0].find = true;
        change(c);
    });
    hears(&mut n, 1, ui(peer, "FLXNET", 0xCE, b""));
    n
}

fn ends(a: &[Action]) -> bool {
    a.iter().any(|a| matches!(a, Action::Disconnect { .. }))
}

/// Anybody can say that they are a node: a user who has gets the prompt all the same.
#[test]
fn a_user_who_has_said_to_be_a_node() {
    // (the call of the one is lower than that of the node, of the other higher)
    for peer in ["DL1USR", "DA1USR"] {
        let mut n = announced(peer, |_| {});
        let (link, a) = comes(&mut n, 1000, 1, peer);
        assert!(!text(&a).contains("PaxNet"), "a node gets no greeting");
        // the first line is one already
        let t = text(&says(&mut n, 5000, link, "p\r"));
        assert!(t.starts_with("PaxNet") && t.matches("=>").count() == 2, "{t}");
        assert!(n.trunks.is_empty() && matches!(n.links[&link].role, Role::Session(_)));
        // it is no neighbour any more: the next time there is the greeting at once
        n.input(at(6000), Input::Down { link, reason: Reason::Normal });
        assert!(text(&comes(&mut n, 7000, 1, peer).1).contains("PaxNet"));
    }
}

/// Who says nothing gets the prompt after a while; a node whose init comes later is one then.
#[test]
fn a_silent_caller_who_has_said_to_be_a_node() {
    let mut n = announced("DL1USR", |_| {});
    let (link, _) = comes(&mut n, 1000, 1, "DL1USR");
    assert!(n.poll(at(1000)).unwrap() <= 1000 + neighbours::SILENT);
    n.poll(at(neighbours::SILENT));
    assert!(!text(&n.take_actions()).contains("PaxNet"));
    n.poll(at(1000 + neighbours::SILENT));
    assert!(text(&n.take_actions()).contains("PaxNet"));
    tells(&mut n, 40_000, link, b"0?  !\r");
    let of = Neighbour { port: Port(1), call: call("DL1USR") };
    assert!(n.trunks.contains_key(&of) && n.flexnet.knows(of) && !n.is_unconfirmed(of));
}

/// Text on the link of a node that has shown itself to be one, on one the node has set up, and
/// an init with the PID of text.
#[test]
fn text_of_a_node_makes_it_no_user() {
    let of = Neighbour { port: Port(1), call: call("DL1USR") };
    let mut n = announced("DL1USR", |_| {});
    let (link, _) = comes(&mut n, 1000, 1, "DL1USR");
    says(&mut n, 1000, link, "0?  !\r");
    says(&mut n, 2000, link, "p\r");
    n.poll(at(100_000));
    assert!(n.trunks.contains_key(&of));
    // also the next time, before its init
    n.input(at(100_000), Input::Down { link, reason: Reason::Normal });
    n.take_actions();
    let (link, _) = comes(&mut n, 101_000, 1, "DL1USR");
    says(&mut n, 102_000, link, "p\r");
    n.poll(at(140_000));
    assert!(n.trunks.contains_key(&of));

    let mut n = announced("DL1USR", |_| {});
    n.poll(at(6000));
    let link = n.trunks[&of].link;
    n.input(at(7000), Input::Up { link });
    n.input(at(7000), Input::Room { link, frames: 1000, most: 1000 });
    says(&mut n, 8000, link, "Welcome\r");
    n.poll(at(100_000));
    assert!(n.trunks.contains_key(&of));
    // the station has set it up anew: it may be its user now
    n.input(at(101_000), Input::Reset { link });
    n.take_actions();
    assert!(text(&says(&mut n, 102_000, link, "p\r")).contains("PaxNet"));
}

/// To say that one is a node opens no port without users, and no way around the limits.
#[test]
fn who_has_said_to_be_a_node_has_no_more_rights() {
    let mut n = announced("DL1USR", |c| c.ports[0].users = false);
    let (link, _) = comes(&mut n, 1000, 1, "DL1USR");
    let a = says(&mut n, 2000, link, "p\r");
    assert!(ends(&a) && !text(&a).contains("PaxNet"));
    // nor a way through the node
    hears(&mut n, 1, ui("DL2USR", "FLXNET", 0xCE, b""));
    hears(&mut n, 2, ui("DL2BBB", "QST", PID_TEXT, b""));
    let link = n.new_link();
    let via = vec![Digi { call: call("DB0NOD"), repeated: true }];
    let (my, peer) = (call("DL2BBB"), call("DL2USR"));
    n.input(at(3000), Input::Incoming { link, port: Port(1), my, peer, via });
    assert_eq!(n.take_actions(), [Action::Refuse { link }]);

    let mut n = announced("DL1USR", |c| c.connects = 1);
    let (_, a) = comes(&mut n, 1000, 1, "DL1USR-1");
    assert!(text(&a).contains("PaxNet"));
    let (link, _) = comes(&mut n, 2000, 1, "DL1USR");
    assert!(ends(&says(&mut n, 3000, link, "p\r")));
}

/// The mailbox is for them as for others, under its call.
#[test]
fn who_has_said_to_be_a_node_reaches_the_mailbox() {
    let mut n = announced("DL1USR", |c| {
        c.calls.push(call("DB0NOD-8"));
        (c.mailbox.on, c.mailbox_call) = (true, Some(call("DB0NOD-8")));
    });
    let link = n.new_link();
    let (my, peer) = (call("DB0NOD-8"), call("DL1USR"));
    n.input(at(1000), Input::Incoming { link, port: Port(1), my, peer, via: vec![] });
    assert!(n.trunks.is_empty() && n.is_in_mailbox(&n.links[&link]));
}

/// Stations that only say they are nodes do not keep a real one away for long.
#[test]
fn invented_nodes_make_room() {
    let mut n = announced("DB0AAA", |_| {});
    let (link, _) = comes(&mut n, 600, 1, "DB0AAA");
    tells(&mut n, 700, link, b"0?  !\r");
    let hears_at = |n: &mut Node, ms, who: &str| {
        let frame = ui(who, "FLXNET", 0xCE, b"");
        n.input(at(ms), Input::Heard { port: Port(1), frame });
        n.take_actions();
        n.flexnet.knows(Neighbour { port: Port(1), call: call(who) })
    };
    // (lower than the call of the node, which waits for them)
    for i in 0..40 {
        assert_eq!(hears_at(&mut n, 1000 + i, &format!("DA{i}XX")), i < 19, "{i}");
    }
    assert!(!hears_at(&mut n, 2000, "DB0NEW"));
    assert!(hears_at(&mut n, 62_000, "DB0NEW"));
    assert_eq!(n.flexnet.peers().count(), 20);
    assert!(n.flexnet.knows(Neighbour { port: Port(1), call: call("DB0AAA") }));
}
