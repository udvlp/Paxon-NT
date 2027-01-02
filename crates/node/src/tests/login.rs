//! LOGIN on a port whose stations log in (the user access over AXUDP).

use super::*;
use crate::User;

const OPEN: Port = Port(9);
const PASSWORD: &str = "the quick brown fox jumps";
const USER: &str = "DL1ABC-7";
const FIRST: &str = "*** LOGIN first\r\r=>";

fn with_login(users: &[(&str, &str)]) -> Config {
    let user = |(call, password): &(&str, &str)| User {
        call: call.to_string(),
        password: password.as_bytes().to_vec(),
    };
    let login = Some(users.iter().map(user).collect());
    let port = PortConfig {
        port: OPEN,
        number: 3,
        name: "users".into(),
        users: true,
        find: true,
        netrom: true,
        login,
        ..PortConfig::default()
    };
    let mut c = config();
    c.ports.push(port);
    c.alias = "NODE".into();
    c.sysop_password = b"the password of the sysop".to_vec();
    c.commands = vec![crate::OwnCommand::parse("BOX db0tst").unwrap()];
    c
}

impl Bed {
    fn at_prompt(&mut self, peer: &str) -> LinkId {
        let (link, a) = self.incoming(OPEN, NODE, peer, "");
        assert_eq!(a[0], Action::Accept { link }, "{peer}");
        let t = self.room(link, 8);
        assert!(text(&t, link).ends_with("=>"), "{t:?}");
        link
    }

    fn refused(&mut self, my: &str, peer: &str, back: &str) -> bool {
        let (link, a) = self.incoming(OPEN, my, peer, back);
        a == [Action::Refuse { link }]
    }

    /// LOGIN with the answer to its question.
    fn log_in(&mut self, link: LinkId, password: &str) -> Vec<Action> {
        let q = self.line(link, "login\r");
        let places = q.lines().flat_map(|l| l.split('\r')).find_map(|l| l.strip_prefix("DB0NOD>"));
        let places = places.unwrap_or_else(|| panic!("no question: {q}"));
        let char = |p: &str| password.as_bytes()[p.parse::<usize>().unwrap() - 1] as char;
        let answer: String = places.split_whitespace().map(char).collect();
        self.room(link, 8);
        self.data(link, &format!("{answer}\r"))
    }

    fn logins(&mut self, calls: &[&str]) -> Vec<Action> {
        let calls = calls.iter().map(|c| call(c)).collect();
        self.input(Input::Logins { port: OPEN, calls })
    }
}

fn ended(a: &[Action], link: LinkId) -> bool {
    a.contains(&Action::Disconnect { link, after_data: false })
}

#[test]
fn before_the_login_there_is_the_prompt_alone() {
    let mut b = Bed::new(with_login(&[("DL1ABC", PASSWORD)]));
    let mut c = b.node.config().clone();
    c.mailbox.on = true;
    c.mailbox_call = Some(call("DB0NOD-1"));
    b.node.set_config(c);
    b.wait(1);
    // nothing but the node itself, and directly
    assert!(b.refused(FAR, USER, "DB0NOD*"), "through the node");
    assert!(b.refused("DB0NOD-1", USER, ""), "the mailbox");
    assert!(b.refused(NODE, USER, "DL9DIG"), "over a digipeater");
    let v = b.at_prompt(USER);
    for line in [
        "c db0tst",
        "c 2:db0tst",
        "box",
        "conv",
        "mail",
        "bbs",
        "t dg1faz hello",
        "find db0tst",
        "sysop",
        "width 40",
        "charset utf8",
    ] {
        assert_eq!(b.line(v, &format!("{line}\r")), FIRST, "{line}");
    }
    assert!(b.line(v, "my\r").starts_with("DB0NOD"));
    assert!(b.line(v, "h login\r").contains("LOGIN"));
    // no node by what it says of itself
    let hello = Input::Data { link: v, pid: 0xCE, data: b"0...".to_vec() };
    assert!(b.input(hello).is_empty());
    assert!(b.line(v, "my\r").starts_with("DB0NOD"));
    // the others keep their ways
    let (near, a) = b.incoming(RADIO, FAR, CALLER, "DB0NOD*");
    assert_eq!(connect(&a).1, NET);
    b.input(Input::Down { link: near, reason: Reason::Normal });
}

#[test]
fn nothing_is_repeated_before_the_login() {
    let mut b = Bed::new(with_login(&[("DL1ABC", PASSWORD)]));
    b.hear(OPEN, USER, "");
    let frame = |src: &str, dest: &str| {
        let (src, dest) = (call(src), call(dest));
        let control = Control::U(Unnumbered::Ui);
        let via = via("DB0NOD*");
        Frame { src, dest, via, control, v2: true, cmd: true, ..Frame::default() }.encode()
    };
    let sent = |a: Vec<Action>| a.iter().any(|a| matches!(a, Action::SendFrame { .. }));
    let from = Input::Digipeat { port: OPEN, frame: frame(USER, FAR) };
    let to = Input::Digipeat { port: NET, frame: frame(FAR, USER) };
    assert!(!sent(b.input(from.clone())));
    assert!(!sent(b.input(to.clone())));
    b.logins(&[USER]);
    assert!(sent(b.input(from)));
    assert!(sent(b.input(to)));
}

#[test]
fn a_login_opens_the_ways() {
    let mut b = Bed::new(with_login(&[("DL1ABC", PASSWORD)]));
    let v = b.at_prompt(USER);
    let a = b.log_in(v, PASSWORD);
    assert!(text(&a, v).starts_with("*** ok\r"), "{a:?}");
    assert!(a.contains(&Action::UserLogin { port: OPEN, peer: call(USER), right: true }));
    assert!(a.contains(&Action::SetLogin { port: OPEN, call: call(USER), on: true }));
    b.logins(&[USER]);
    assert_eq!(b.line(v, "login\r"), "*** ok\r\r=>");
    let (far, port, ..) = connect(&b.data(v, "c db0tst\r"));
    assert_eq!(port, NET);
    b.input(Input::Up { link: far });
    // somebody else has the callsign now: both ends go
    let a = b.logins(&[]);
    assert!(ended(&a, v), "{a:?}");
    let a = b.input(Input::Down { link: v, reason: Reason::Normal });
    assert!(a.iter().any(|a| matches!(a, Action::Disconnect { link, .. } if *link == far)));
    assert!(b.refused(FAR, USER, "DB0NOD*"));
}

/// Nobody reaches a station that is not logged in through the node.
#[test]
fn nobody_is_connected_with_a_station_not_logged_in() {
    let mut b = Bed::new(with_login(&[("DL1ABC", PASSWORD)]));
    b.hear(OPEN, USER, "");
    let v = b.visitor();
    let no = format!("*** failure with {USER}\r\r=>");
    assert_eq!(b.line(v, &format!("c {USER}\r")), no);
    assert_eq!(b.line(v, &format!("c 3:{USER}\r")), no);
    let (link, a) = b.incoming(RADIO, USER, "DL5XYZ", "DB0NOD*");
    assert_eq!(a, [Action::Refuse { link }]);
    b.logins(&[USER]);
    assert_eq!(connect(&b.data(v, &format!("c {USER}\r"))).1, OPEN);
}

#[test]
fn wrong_answers_and_strangers() {
    let mut b = Bed::new(with_login(&[("DL1ABC", PASSWORD), ("DL2SHO", "short")]));
    let stranger = b.at_prompt("DL9ZZZ");
    let text = b.line(stranger, "login\r");
    assert!(text.starts_with("*** DL9ZZZ is not registered"), "{text}");
    let short = b.at_prompt("DL2SHO");
    assert!(b.line(short, "login\r").contains("not registered"));
    let v = b.at_prompt(USER);
    let question = b.line(v, "login\r");
    assert_eq!(b.line(v, "xxxxx\r"), "\r=>");
    assert_eq!(b.line(v, "login\r"), question, "the same places until they are right");
    b.line(v, "xxxxx\r");
    b.line(v, "login\r");
    b.line(v, "xxxxx\r");
    assert_eq!(b.line(v, "login\r"), "*** not possible\r\r=>");
    assert_eq!(b.line(v, "c db0tst\r"), FIRST);
    b.ms += 3_600_000;
    b.log_in(v, PASSWORD);
    assert_ne!(b.line(v, "mh\r"), FIRST);
    // on other ports there is none
    let radio = b.visitor();
    assert_eq!(b.line(radio, "login\r"), "*** nobody logs in on this port\r\r=>");
}

/// Another password, or none: the login is gone. What the device has kept of it as well.
#[test]
fn the_sysop_takes_a_login_back() {
    let out = Action::SetLogin { port: OPEN, call: call(USER), on: false };
    for users in [vec![], vec![("DL1ABC", "another password, long enough")]] {
        let mut b = Bed::new(with_login(&[("DL1ABC", PASSWORD)]));
        b.logins(&[USER]);
        let v = b.at_prompt(USER);
        b.node.set_config(with_login(&[("DL1ABC", PASSWORD), ("DL9ZZZ", PASSWORD)]));
        assert!(!ended(&b.wait(1), v), "somebody else has been registered");
        b.node.set_config(with_login(&users));
        let a = b.wait(1);
        assert!(ended(&a, v) && a.contains(&out), "{a:?}");
    }
    let mut b = Bed::new(with_login(&[]));
    assert_eq!(b.logins(&[USER]), [out]);
    assert!(b.refused(FAR, USER, "DB0NOD*"));
}
