//! What the engine does for a node: links under the calls of others, connects through the node,
//! frames of any PID, frames to repeat on another port.

use ax25::{
    Callsign, ConnectError, Control, Digi, Engine, Event, EventKind, Frame, FrameKind, PID_TEXT,
    Params, Reason, State, Unnumbered, Version, via_to_string,
};

const NODE: &str = "DB0NOD";
const CALLER: &str = "DG1FAZ-1";
const FAR: &str = "DB0TST";

fn call(s: &str) -> Callsign {
    Callsign::parse(s).unwrap()
}

/// The digipeaters "A* B* C": each with a star has repeated.
fn via(s: &str) -> Vec<Digi> {
    s.split_whitespace()
        .map(|w| Digi { call: call(w.trim_end_matches('*')), repeated: w.ends_with('*') })
        .collect()
}

fn marks(via: &[Digi]) -> String {
    let all: Vec<String> =
        via.iter().map(|d| format!("{}{}", d.call, if d.repeated { "*" } else { "" })).collect();
    all.join(" ")
}

fn engine(own: &str, p: Params) -> Engine {
    let mut e = Engine::new();
    e.set_params(Params { irtt: 500, t2: 100, ..p });
    e.set_own_calls(&[own]);
    e
}

fn node_port() -> Engine {
    let mut e = Engine::new();
    e.set_params(Params { irtt: 500, t2: 100, ..Params::default() });
    e.set_node_calls(&[call(NODE)]);
    e
}

fn frame(src: &str, dest: &str, path: &str, control: impl Into<Control>, pf: bool) -> Frame {
    Frame {
        src: call(src),
        dest: call(dest),
        via: via(path),
        control: control.into(),
        pf,
        cmd: true,
        v2: true,
        ..Frame::default()
    }
}

fn sent(e: &mut Engine) -> Vec<Frame> {
    e.process();
    e.take_outbox().iter().map(|f| Frame::decode(f).unwrap()).collect()
}

fn incoming(e: &mut Engine) -> Option<(u32, String, String, String)> {
    e.take_events().into_iter().find_map(|ev| match ev.kind {
        EventKind::NodeIncoming { my, peer, via } => {
            Some((ev.handle, my.to_string(), peer.to_string(), marks(&via)))
        }
        EventKind::Incoming => panic!("a connect for the program"),
        _ => None,
    })
}

/// Hands the frames of `a` and `b` to each other for `ms`; the events of both.
fn run(a: &mut Engine, b: &mut Engine, ms: u32) -> (Vec<Event>, Vec<Event>) {
    let (mut ea, mut eb) = (Vec::new(), Vec::new());
    for _ in 0..ms / 10 {
        a.advance(10);
        b.advance(10);
        a.process();
        b.process();
        for f in a.take_outbox() {
            b.input(&f);
        }
        for f in b.take_outbox() {
            a.input(&f);
        }
        ea.extend(a.take_events());
        eb.extend(b.take_events());
    }
    (ea, eb)
}

#[test]
fn a_connect_through_the_node_waits_for_it() {
    let mut e = node_port();
    // one digipeater before the node, one after it
    let sabm = frame(CALLER, FAR, "DB0AAA* DB0NOD DB0ZZZ", Unnumbered::Sabm, true);
    e.input(&sabm.encode());
    let (h, my, peer, back) = incoming(&mut e).unwrap();
    assert_eq!((my.as_str(), peer.as_str()), (FAR, CALLER));
    assert_eq!(back, "DB0ZZZ* DB0NOD* DB0AAA");
    // no answer before the node has decided, nor for a repeated SABM
    e.input(&sabm.encode());
    assert!(sent(&mut e).is_empty());
    assert!(incoming(&mut e).is_none());

    e.accept(h);
    let ua = &sent(&mut e)[0];
    assert_eq!((ua.kind(), ua.pf), (FrameKind::UA, true));
    assert_eq!((ua.src, ua.dest), (call(FAR), call(CALLER)));
    assert_eq!(marks(&ua.via), "DB0ZZZ* DB0NOD* DB0AAA");
    assert_eq!(via_to_string(&ua.via, true), "DB0ZZZ DB0NOD* DB0AAA");

    // the answers to frames of the caller take the same way, and so do our own frames
    let mut i = frame(CALLER, FAR, "DB0AAA* DB0NOD DB0ZZZ", Control::I { ns: 0, nr: 0 }, true);
    i.pid = 0xCF;
    i.info = b"net".to_vec();
    e.input(&i.encode());
    assert!(e.send_info(h, PID_TEXT, b"back".to_vec()));
    let out = sent(&mut e);
    assert_eq!(out.iter().map(Frame::kind).collect::<Vec<_>>(), [FrameKind::RR, FrameKind::I]);
    for f in &out {
        assert_eq!(marks(&f.via), "DB0ZZZ* DB0NOD* DB0AAA");
    }
    let got: Vec<EventKind> = e.take_events().into_iter().map(|e| e.kind).collect();
    assert_eq!(got, [EventKind::NodeData { pid: 0xCF, data: b"net".to_vec() }]);
}

#[test]
fn a_refused_connect_through_the_node_gets_a_dm() {
    let mut e = node_port();
    e.input(&frame(CALLER, FAR, NODE, Unnumbered::Sabm, true).encode());
    let (h, ..) = incoming(&mut e).unwrap();
    e.refuse(h, true);
    let dm = &sent(&mut e)[0];
    assert_eq!((dm.kind(), marks(&dm.via).as_str()), (FrameKind::DM, "DB0NOD*"));
    assert!(e.link_info(h).is_none());
}

#[test]
fn both_halves_under_the_calls_of_the_stations() {
    // the caller and the destination are ordinary stations, each on a port of the node
    let mut a = engine(CALLER, Params::default());
    let mut b = engine(FAR, Params::default());
    let (mut near, mut far) = (node_port(), node_port());
    let ha = a.connect(CALLER, "DB0TST via DB0NOD").unwrap();
    let (_, ev) = run(&mut a, &mut near, 100);
    let (hn, my, peer) = ev
        .into_iter()
        .find_map(|e| match e.kind {
            EventKind::NodeIncoming { my, peer, .. } => Some((e.handle, my, peer)),
            _ => None,
        })
        .unwrap();

    let hf = far.connect_as(peer, my, via("DB0NOD*")).unwrap();
    let (_, ev) = run(&mut far, &mut b, 100);
    let path: Vec<_> = ev.iter().filter(|e| e.kind == EventKind::Incoming).collect();
    assert_eq!(path[0].path, "DG1FAZ-1 DB0NOD", "the destination sees the caller");
    let hb = path[0].handle;
    b.accept(hb);
    let (ev, _) = run(&mut far, &mut b, 100);
    assert!(ev.iter().any(|e| e.handle == hf && e.kind == EventKind::Connected));

    // only now the caller gets its UA
    assert_eq!(a.link_info(ha).unwrap().state, State::LinkSetup);
    near.accept(hn);
    let (ev, _) = run(&mut a, &mut near, 100);
    assert!(ev.iter().any(|e| e.kind == EventKind::Connected));

    // both ways
    a.send_data(ha, b"to the destination");
    let (_, ev) = run(&mut a, &mut near, 500);
    let data = EventKind::NodeData { pid: PID_TEXT, data: b"to the destination".to_vec() };
    assert!(ev.iter().any(|e| e.handle == hn && e.kind == data));
    assert!(far.send_info(hf, PID_TEXT, b"to the destination".to_vec()));
    b.send_data(hb, b"to the caller");
    let (ev_far, ev_b) = run(&mut far, &mut b, 500);
    assert!(ev_b.iter().any(|e| e.kind == EventKind::Data(b"to the destination".to_vec())));
    let data = EventKind::NodeData { pid: PID_TEXT, data: b"to the caller".to_vec() };
    assert!(ev_far.iter().any(|e| e.handle == hf && e.kind == data));

    // the destination ends the link
    b.disconnect(hb, true);
    let (ev, _) = run(&mut far, &mut b, 500);
    assert!(ev.iter().any(|e| e.handle == hf && e.kind == EventKind::Disconnected(Reason::Normal)));
    assert!(far.link_info(hf).is_none());
}

#[test]
fn node_links_and_the_programs_own_do_not_mix() {
    // the program is connected to the caller under the call the caller also reaches through
    // the node
    let mut e = node_port();
    e.set_own_calls(&[FAR]);
    e.input(&frame(CALLER, FAR, "", Unnumbered::Sabm, true).encode());
    let ev = e.take_events();
    assert_eq!(ev[0].kind, EventKind::Incoming);
    let direct = ev[0].handle;
    e.accept(direct);
    e.input(&frame(CALLER, FAR, NODE, Unnumbered::Sabm, true).encode());
    let (through, ..) = incoming(&mut e).unwrap();
    e.accept(through);
    e.take_outbox();

    for (path, data) in [("", b"direct"), (NODE, b"by way")] {
        let mut i = frame(CALLER, FAR, path, Control::I { ns: 0, nr: 0 }, false);
        i.pid = PID_TEXT;
        i.info = data.to_vec();
        e.input(&i.encode());
    }
    e.process();
    let got: Vec<(u32, EventKind)> =
        e.take_events().into_iter().map(|e| (e.handle, e.kind)).collect();
    let by_way = EventKind::NodeData { pid: PID_TEXT, data: b"by way".to_vec() };
    assert_eq!(got, [(direct, EventKind::Data(b"direct".to_vec())), (through, by_way)]);

    // each pair of calls once per way
    let (my, peer) = (call(FAR), call(CALLER));
    assert_eq!(e.connect(FAR, CALLER), Err(ConnectError::Exists));
    assert_eq!(e.connect_as(my, peer, via("DB0NOD*")), Err(ConnectError::Exists));
    assert!(e.connect_as(my, peer, via("DB0NOD-1*")).is_ok());
    assert_eq!(e.connect_as(my, my, Vec::new()), Err(ConnectError::BadCall));
    // each is kept across a restart in its own way
    assert!(e.link_snapshot(direct).is_some() && e.node_link_snapshot(direct).is_none());
    assert!(e.link_snapshot(through).is_none() && e.node_link_snapshot(through).is_some());
}

#[test]
fn a_link_to_the_node_carries_every_pid() {
    // Y 0: the program takes no links, the node does
    let mut e = node_port();
    e.set_params(Params { max_links: 0, ..*e.params() });
    let mut peer = Engine::new();
    peer.set_params(*node_port().params());
    let h = peer.connect_as(call("DB0ABC"), call(NODE), Vec::new()).unwrap();
    let (_, ev) = run(&mut peer, &mut e, 100);
    let hn = ev[0].handle;
    assert!(matches!(ev[0].kind, EventKind::NodeIncoming { my, .. } if my == call(NODE)));
    e.accept(hn);
    run(&mut peer, &mut e, 100);
    let frames = [(0xCE, &b"0 1\r"[..]), (0xCF, b""), (PID_TEXT, b"text"), (0xCC, b"\x45")];
    for (pid, data) in frames {
        assert!(peer.send_info(h, pid, data.to_vec()));
    }
    let (_, ev) = run(&mut peer, &mut e, 2000);
    let got: Vec<(u8, Vec<u8>)> = ev
        .into_iter()
        .filter_map(|e| match e.kind {
            EventKind::NodeData { pid, data } => Some((pid, data)),
            _ => None,
        })
        .collect();
    assert_eq!(got, frames.map(|(p, d)| (p, d.to_vec())));
    assert_eq!(peer.link_info(h).unwrap().unack, 0);
    // one I frame or none
    assert!(peer.send_info(h, 0xCF, vec![0; 256]));
    assert!(!peer.send_info(h, 0xCF, vec![0; 257]));
}

#[test]
fn a_link_of_the_program_drops_other_pids() {
    let mut e = engine(FAR, Params::default());
    e.input(&frame(CALLER, FAR, "", Unnumbered::Sabm, true).encode());
    let h = e.take_events()[0].handle;
    e.accept(h);
    let mut i = frame(CALLER, FAR, "", Control::I { ns: 0, nr: 0 }, true);
    i.pid = 0xCF;
    i.info = b"net".to_vec();
    e.input(&i.encode());
    e.process();
    assert!(e.take_events().is_empty());
}

#[test]
fn frames_to_repeat_go_to_the_node() {
    let mut e = node_port();
    e.set_own_calls(&["DB0DIG"]);
    e.set_params(Params { digipeat: true, ..*e.params() });
    let mut ui = frame(CALLER, "APRS", "DB0AAA* DB0NOD DB0ZZZ", Unnumbered::Ui, false);
    ui.pid = 0xCC;
    ui.info = b"\x45\x00".to_vec();
    e.input(&ui.encode());
    assert!(sent(&mut e).is_empty(), "the node chooses the port");
    let ev = e.take_events();
    let [Event { kind: EventKind::NodeDigipeat(raw), .. }] = &ev[..] else {
        panic!("{ev:?}");
    };
    ui.via[1].repeated = true;
    assert_eq!(Frame::decode(raw).as_ref(), Some(&ui));

    // on another port
    let mut other = node_port();
    assert!(other.send_frame(raw.clone()));
    assert_eq!(sent(&mut other), [ui]);
    assert!(!other.send_frame(b"no frame".to_vec()));

    // frames of a link the node does not have as well (it may have started again)
    e.input(&frame(CALLER, FAR, NODE, Unnumbered::Disc, true).encode());
    assert!(matches!(e.take_events()[0].kind, EventKind::NodeDigipeat(_)));
    // an own call still repeats by itself, another call not at all
    e.input(&frame(CALLER, FAR, "DB0DIG", Unnumbered::Sabm, true).encode());
    e.input(&frame(CALLER, FAR, "DB0XYZ", Unnumbered::Sabm, true).encode());
    assert_eq!(marks(&sent(&mut e)[0].via), "DB0DIG*");
    assert!(e.take_events().is_empty());
}

/// UI and TEST between two stations are none of the link they have through the node.
#[test]
fn frames_beside_a_link_through_the_node_are_repeated() {
    let mut e = node_port();
    e.input(&frame(CALLER, FAR, NODE, Unnumbered::Sabm, true).encode());
    let (h, ..) = incoming(&mut e).unwrap();
    e.accept(h);
    sent(&mut e);
    e.take_events();
    for kind in [Unnumbered::Ui, Unnumbered::Test] {
        let mut f = frame(CALLER, FAR, NODE, kind, true);
        f.info = b"are you there".to_vec();
        if kind == Unnumbered::Ui {
            f.pid = PID_TEXT;
        }
        e.input(&f.encode());
        assert!(sent(&mut e).is_empty(), "{kind:?}: the far station answers");
        let ev = e.take_events();
        let [Event { kind: EventKind::NodeDigipeat(raw), .. }] = &ev[..] else {
            panic!("{kind:?}: {ev:?}");
        };
        f.via[0].repeated = true;
        assert_eq!(Frame::decode(raw), Some(f));
    }
}

#[test]
fn nothing_is_answered_for_the_stations_of_a_node_link() {
    // the node has a link under the call of the caller: a poll of a third station to the caller
    // is none of our business
    let mut e = node_port();
    e.connect_as(call(CALLER), call(FAR), via("DB0NOD*")).unwrap();
    e.take_outbox();
    e.input(&frame("DB0XYZ", CALLER, "", Unnumbered::Disc, true).encode());
    e.input(&frame("DB0XYZ", CALLER, "", Unnumbered::Sabm, true).encode());
    // nor what the destination sends the caller without the node
    e.input(&frame(FAR, CALLER, "", Unnumbered::Ua, true).encode());
    assert!(sent(&mut e).is_empty());
    assert!(e.take_events().is_empty());
}

#[test]
fn a_link_through_the_next_node_starts_with_sabm() {
    // FlexNet passes a SABME on to nobody and says nothing
    let mut e = node_port();
    e.set_params(Params { version: Some(Version::Connect), ..*e.params() });
    let mut kind = |path| {
        e.connect_as(call(CALLER), call(FAR), via(path)).unwrap();
        sent(&mut e)[0].kind()
    };
    assert_eq!(kind("DB0NOD* DB0FLX"), FrameKind::SABM);
    assert_eq!(kind("DB0NOD-1*"), FrameKind::SABME, "to the station itself");
}

#[test]
fn modulo_128_through_the_node() {
    let v22 = Params { version: Some(Version::Connect), ..Params::default() };
    let mut a = engine(CALLER, v22);
    let mut near = node_port();
    near.set_params(Params { version: Some(Version::Accept), ..*near.params() });
    let h = a.connect(CALLER, "DB0TST via DB0NOD").unwrap();
    let (_, ev) = run(&mut a, &mut near, 100);
    let hn = ev[0].handle;
    near.accept(hn);
    run(&mut a, &mut near, 1000);
    let data: Vec<u8> = (0..4000u32).map(|n| n as u8).collect();
    a.send_data(h, &data);
    let (_, ev) = run(&mut a, &mut near, 10_000);
    let got: Vec<u8> = ev
        .into_iter()
        .filter_map(|e| match e.kind {
            EventKind::NodeData { data, .. } => Some(data),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(got, data);
    assert!(a.link_snapshot(h).unwrap().modulo_128);
}

/// While the node connects further on, the caller gives up on AX.25 2.2 or starts again with it:
/// the link has the modulo of the last connect, which the UA answers.
#[test]
fn a_connect_repeated_with_another_modulo_before_the_answer() {
    for (first, last) in
        [(Unnumbered::Sabme, Unnumbered::Sabm), (Unnumbered::Sabm, Unnumbered::Sabme)]
    {
        let mut e = node_port();
        e.input(&frame(CALLER, FAR, NODE, first, true).encode());
        let (h, ..) = incoming(&mut e).unwrap();
        e.input(&frame(CALLER, FAR, NODE, last, false).encode());
        assert!(sent(&mut e).is_empty() && incoming(&mut e).is_none());
        e.accept(h);
        let ua = &sent(&mut e)[0];
        assert_eq!((ua.kind(), ua.pf), (FrameKind::UA, false), "as the last one asked");

        let ext = last == Unnumbered::Sabme;
        let i = frame(CALLER, FAR, NODE, Control::I { ns: 0, nr: 0 }, true);
        let i = Frame { ext, pid: PID_TEXT, info: b"abc".to_vec(), ..i };
        e.input(&i.encode());
        e.process();
        let data = EventKind::NodeData { pid: PID_TEXT, data: b"abc".to_vec() };
        assert!(e.take_events().iter().any(|e| e.kind == data), "{last:?}");
        let rr = Frame::decode_mod(&e.take_outbox()[0], ext).unwrap();
        assert_eq!((rr.kind(), rr.nr(), rr.pf), (FrameKind::RR, Some(1), true), "{last:?}");
        assert!(rr.info.is_empty(), "{last:?}");
    }
}

/// A link through the node goes on in a new engine: with its way, and the frames that wait with
/// their PIDs, in both directions.
#[test]
fn a_link_of_the_node_across_a_restart() {
    let mut a = engine(CALLER, Params::default());
    let mut near = node_port();
    let ha = a.connect(CALLER, "DB0TST via DB0NOD").unwrap();
    let (_, ev) = run(&mut a, &mut near, 100);
    let hn = ev.iter().find(|e| matches!(e.kind, EventKind::NodeIncoming { .. })).unwrap().handle;
    // not answered yet: nothing to keep
    assert!(near.node_link_snapshot(hn).is_none());
    near.accept(hn);
    run(&mut a, &mut near, 500);
    a.send_data(ha, b"one");
    run(&mut a, &mut near, 500);

    // what waits there at the end
    near.send_info(hn, 0xCF, b"net".to_vec());
    near.send_info(hn, PID_TEXT, b"text".to_vec());
    let kept = near.node_link_snapshot(hn).unwrap();
    let mut again = node_port();
    assert!(again.restore_node_link(hn, &kept));
    assert!(!again.restore_node_link(hn, &kept), "it is there");
    assert!(!again.restore_node_link(hn + 1, &kept), "with other calls only");
    a.send_data(ha, b"two");
    let (_, ev) = run(&mut a, &mut again, 3000);
    let data = EventKind::NodeData { pid: PID_TEXT, data: b"two".to_vec() };
    assert_eq!(ev.into_iter().map(|e| (e.handle, e.kind)).collect::<Vec<_>>(), [(hn, data)]);
    assert_eq!(again.link_info(hn).unwrap().unack, 0, "the station has got both");
    let info = a.link_info(ha).unwrap();
    assert_eq!((info.state, info.unack), (State::InfoTransfer, 0));

    // one that ends is not kept
    again.send_info(hn, PID_TEXT, b"73".to_vec());
    again.disconnect(hn, false);
    assert!(again.node_link_snapshot(hn).is_none());
}

/// The calls of other programs: connects to them are the host's to answer, an own call stays
/// the program's, and nothing is repeated through them.
#[test]
fn guests() {
    let mut e = engine("DL1OWN", Params::default());
    e.set_guest_calls(&[call("DL1GST-5"), call("DL1OWN")]);
    e.input(&frame(CALLER, "DL1GST-5", "DB0ABC*", Unnumbered::Sabm, true).encode());
    let ev = e.take_events();
    let [Event { handle, kind: EventKind::NodeIncoming { my, peer, via }, .. }] = &ev[..] else {
        panic!("{ev:?}")
    };
    assert_eq!((*my, *peer, marks(via).as_str()), (call("DL1GST-5"), call(CALLER), "DB0ABC"));
    e.accept(*handle);
    assert_eq!(sent(&mut e)[0].kind(), FrameKind::UA);
    e.input(&frame(CALLER, "DL1OWN", "", Unnumbered::Sabm, true).encode());
    assert!(matches!(e.take_events()[..], [Event { kind: EventKind::Incoming, .. }]));
    let ui = frame(CALLER, "APRS", "DL1GST-5", Unnumbered::Ui, false);
    e.input(&ui.encode());
    assert!(e.take_events().is_empty() && sent(&mut e).is_empty());
}
