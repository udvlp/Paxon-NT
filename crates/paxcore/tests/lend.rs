//! Ports lent to another Paxon: who has them, what goes over them and who answers there.

mod common;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use ax25::{Callsign, Control, Frame, Params, Unnumbered};
use common::{Station, settings};
use paxcore::testing::{TestNet, ch};
use paxcore::{
    Command, ConnectError, DeviceStatus, DisconnectReason, Event, LentPort, LoanCommand, LoanEnd,
    LoanEvent, LoanRefusal, LoopbackPort, NoExtensions, PortId, RawFrame, RequestId,
};

const PORT: PortId = PortId(0);
const REQUEST: RequestId = RequestId(5);

fn params() -> Params {
    Params { irtt: 100, t2: 10, t3: 0, n2: 3, max_frame: 7, ..Params::default() }
}

/// The owner of the port and a station on the air, with the frames the owner's port sends.
fn owner_and_other() -> (Station, Station, Receiver<Vec<u8>>) {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (tap, sent) = mpsc::channel();
    let station = |call: &str, port: LoopbackPort| {
        let s = Station::new(&net, settings(call, &[0]), Arc::new(NoExtensions));
        s.cmd(s.core.devices().add_port(PORT, Box::new(port), params(), Vec::new()));
        s
    };
    let (mut owner, other) = (station("DG1FAZ", pa.with_tap(tap)), station("DB0TST", pb));
    owner.wait("ready", ready);
    (owner, other, sent)
}

fn ready(e: &Event) -> bool {
    matches!(e, Event::PortStatus { status: DeviceStatus::Ready, .. })
}

fn lent_ports(s: &mut Station) -> Vec<LentPort> {
    s.cmd(Command::LentPorts { request: REQUEST });
    match s.wait("lent ports", |e| matches!(e, Event::LentPorts { .. })) {
        Event::LentPorts { ports, .. } => ports,
        _ => unreachable!(),
    }
}

fn borrow(s: &mut Station, port: &str, by: &str) -> Result<u32, LoanRefusal> {
    s.cmd(Command::BorrowPort { request: REQUEST, port: port.into(), by: by.into() });
    match s.wait("borrowed", |e| matches!(e, Event::PortBorrowed { .. })) {
        Event::PortBorrowed { loan: Some(loan), refused: None, .. } => Ok(loan),
        Event::PortBorrowed { loan: None, refused: Some(r), .. } => Err(r),
        e => panic!("{e:?}"),
    }
}

/// Lends the port and borrows it.
fn lend(s: &mut Station) -> u32 {
    s.core.lent(vec![PORT]);
    let id = lent_ports(s)[0].id.clone();
    borrow(s, &id, "buero").unwrap()
}

fn frame(src: &str, dest: &str, control: Unnumbered) -> Frame {
    Frame {
        src: Callsign::parse(src).unwrap(),
        dest: Callsign::parse(dest).unwrap(),
        control: Control::U(control),
        cmd: true,
        pf: true,
        v2: true,
        ..Frame::default()
    }
}

fn frames(sent: &Receiver<Vec<u8>>) -> Vec<String> {
    let line = |f: Vec<u8>| {
        let f = Frame::decode(&f).expect("a frame");
        let Control::U(control) = f.control else { panic!("{f:?}") };
        format!("{}>{} {control:?}", f.src, f.dest)
    };
    sent.try_iter().map(line).collect()
}

fn ended(loan: u32, why: LoanEnd) -> impl Fn(&Event) -> bool {
    move |e| matches!(e, Event::Loan { loan: l, what: LoanEvent::Ended { why: w } } if (*l, *w) == (loan, why))
}

/// Only a port that is lent can be borrowed, by one at a time; the same key takes its own loan
/// over.
#[test]
fn a_lent_port_has_one_borrower() {
    let (mut a, _b, _sent) = owner_and_other();
    assert_eq!(lent_ports(&mut a), []);
    assert_eq!(borrow(&mut a, "nothing", "buero"), Err(LoanRefusal::UnknownPort));
    a.core.lent(vec![PORT]);
    let lent = lent_ports(&mut a);
    assert_eq!((lent.len(), lent[0].by.as_str()), (1, ""));
    let id = lent[0].id.clone();
    let first = borrow(&mut a, &id, "buero").unwrap();
    assert_eq!(lent_ports(&mut a)[0].by, "buero");
    let in_use = LoanRefusal::InUse { by: "buero".into() };
    assert_eq!(borrow(&mut a, &id, "laptop"), Err(in_use));
    let second = borrow(&mut a, &id, "buero").unwrap();
    a.wait("replaced", ended(first, LoanEnd::Replaced));
    a.cmd(Command::Loan { loan: second, what: LoanCommand::End });
    assert_eq!(lent_ports(&mut a)[0].by, "");
    assert!(borrow(&mut a, &id, "laptop").is_ok());
    a.core.lent(Vec::new());
    assert_eq!(lent_ports(&mut a), []);
    assert_eq!(borrow(&mut a, &id, "buero"), Err(LoanRefusal::NotLent));
}

/// What the port shows says who has it.
#[test]
fn the_state_of_a_lent_port_names_the_borrower() {
    let (mut a, _b, _sent) = owner_and_other();
    let status = |a: &mut Station, text: &str| {
        a.wait(text, |e| matches!(e, Event::PortStatus { status: DeviceStatus::Ready, detail, .. } if detail == text))
    };
    let loan = lend(&mut a);
    status(&mut a, "verliehen, nicht in Benutzung");
    status(&mut a, "verliehen an buero");
    a.cmd(Command::Loan { loan, what: LoanCommand::End });
    status(&mut a, "verliehen, nicht in Benutzung");
}

/// The borrower gets what is received and sends its own; the core of the port answers nothing
/// and takes no connect there.
#[test]
fn the_borrower_alone_uses_the_port() {
    let (mut a, mut b, sent) = owner_and_other();
    let loan = lend(&mut a);
    b.cmd(Command::Connect {
        request: REQUEST,
        channel: None,
        port: PORT,
        radio: None,
        my_call: "DB0TST".into(),
        path: "DG1FAZ".into(),
    });
    let got = a.wait("a frame", |e| matches!(e, Event::Loan { what: LoanEvent::Frame { .. }, .. }));
    let Event::Loan { loan: l, what: LoanEvent::Frame { frame: f } } = got else { unreachable!() };
    let f = Frame::decode(&f.data).unwrap();
    assert_eq!(
        (l, f.src.to_string(), f.dest.to_string()),
        (loan, "DB0TST".into(), "DG1FAZ".into())
    );
    assert_eq!(frames(&sent), [""; 0], "the owner does not answer");
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Err(ConnectError::DeviceError));
    // the borrower answers
    let data = Frame { cmd: false, ..frame("DG1FAZ", "DB0TST", Unnumbered::Ua) }.encode();
    // (and a short frame of FlexNet, which is none of AX.25 as it stands, goes out as it is)
    let short = vec![0x04, 0x01, 0x20, 0x00];
    let both = vec![RawFrame { data: data.clone() }, RawFrame { data: short.clone() }];
    a.cmd(Command::Loan { loan, what: LoanCommand::Frames { frames: both } });
    b.connected(1);
    assert_eq!(sent.try_iter().collect::<Vec<_>>(), [data, short]);
}

/// A connection of the owner ends when it lends the port, the other station is told; back
/// again, the port takes connects as before.
#[test]
fn lending_and_taking_back_while_it_runs() {
    let (mut a, mut b, _sent) = owner_and_other();
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(1));
    a.connected(1);
    b.connected(1);
    let loan = lend(&mut a);
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    a.core.lent(Vec::new());
    a.wait("returned", ended(loan, LoanEnd::Returned));
    // (what the borrower still sends is no longer taken)
    let data = frame("DG1FAZ", "DB0TST", Unnumbered::Sabm).encode();
    let what = LoanCommand::Frames { frames: vec![RawFrame { data }] };
    a.cmd(Command::Loan { loan, what });
    assert_eq!(b.connect("DB0TST", "DG1FAZ"), Ok(1));
    b.connected(1);
    a.connected(1);
    a.cmd(Command::Disconnect { channel: ch(1) });
    a.disconnected(1);
}

/// Without a borrower the port is silent for a minute, then it turns connects down: those to
/// the calls of its owner and those to the calls the borrower has sent under.
#[test]
fn without_a_borrower_connects_are_turned_down() {
    let (mut a, mut b, sent) = owner_and_other();
    let loan = lend(&mut a);
    let data = frame("DL5XY-3", "QST", Unnumbered::Ui).encode();
    a.cmd(Command::Loan { loan, what: LoanCommand::Frames { frames: vec![RawFrame { data }] } });
    a.cmd(Command::Loan { loan, what: LoanCommand::End });
    a.advance(Duration::from_secs(50));
    sent.try_iter().count();
    let sabm = |b: &Station, dest: &str| {
        b.cmd(Command::Connect {
            request: REQUEST,
            channel: None,
            port: PORT,
            radio: None,
            my_call: "DB0TST".into(),
            path: dest.into(),
        });
    };
    sabm(&b, "DG1FAZ");
    a.advance(Duration::from_secs(5));
    assert_eq!(frames(&sent), [""; 0], "silent");
    b.cmd(Command::Disconnect { channel: ch(1) });
    b.disconnected(1);
    a.advance(Duration::from_secs(10));
    for call in ["DG1FAZ", "DL5XY-3"] {
        sabm(&b, call);
        assert_eq!(b.disconnected(1), DisconnectReason::Busy, "{call}");
    }
    let dm = |call: &str| format!("{call}>DB0TST Dm");
    let answers = frames(&sent);
    assert!(answers.contains(&dm("DG1FAZ")) && answers.contains(&dm("DL5XY-3")), "{answers:?}");
    assert!(!a.log.iter().any(|e| matches!(e, Event::Connected { .. })));
    // a borrower again: silent at once
    let id = lent_ports(&mut a)[0].id.clone();
    borrow(&mut a, &id, "buero").unwrap();
    sabm(&b, "DG1FAZ");
    a.advance(Duration::from_secs(5));
    assert_eq!(frames(&sent), [""; 0]);
}

/// The borrower learns that the device does not work, and a port removed ends the loan.
#[test]
fn the_borrower_learns_of_the_device() {
    let (mut a, _b, _sent) = owner_and_other();
    let loan = lend(&mut a);
    a.cmd(Command::RemovePort { port: PORT });
    a.wait("gone", ended(loan, LoanEnd::Gone));
    assert_eq!(borrow(&mut a, "A", "buero"), Err(LoanRefusal::UnknownPort));
}
