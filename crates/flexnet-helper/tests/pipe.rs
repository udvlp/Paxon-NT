//! The whole pipe path: Paxon's `ProxyKernel` against the helper `paxon-flexnet --fake`, which
//! serves an in-memory kernel. Runs on every system, without FlexNet.
//!
//! The helper is the one built with the tests (host target); `PAXON_FLEXNET_TEST_HELPER` names
//! another one, e.g. the i686 build, to test it against the 64-bit Paxon side.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use devices::flexnet::{FlexnetDevice, Kernel, KernelMonitor, ProxyKernel, Timing, cmd, stat};
use devices::hostmode::{
    DiscLevel, LinkCommand, LinkDevice, LinkEvent, LinkSink, Reason, Startup, monitor,
};
use devices::{Detail, DeviceEvent, DeviceStatus, FlexFault};
use flexnet_api::fake::FakeKernel;

fn helper() -> PathBuf {
    std::env::var_os("PAXON_FLEXNET_TEST_HELPER")
        .filter(|p| !p.is_empty())
        .map_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_paxon-flexnet")), PathBuf::from)
}

fn fake() -> ProxyKernel {
    ProxyKernel::spawn(&helper(), &["--fake"]).expect("helper starts")
}

/// Every kernel call gives through the pipe what it gives on the kernel itself.
#[test]
fn same_answers_as_the_kernel_itself() {
    let mut p = fake();
    let mut k = FakeKernel::default();
    assert!(p.failure().is_none());
    assert_eq!(p.version(), k.version());
    assert_eq!(p.digi(), k.digi());
    assert_eq!(p.channels(), k.channels());

    let (mut pf, ppath) = p.build_frame("DL1XYZ", "DB0ABC 3 DB0XYZ", 3);
    let (mut kf, kpath) = k.build_frame("DL1XYZ", "DB0ABC 3 DB0XYZ", 3);
    assert_eq!(ppath, kpath);
    assert_eq!(p.qso_of(&mut pf), k.qso_of(&mut kf));
    let q = p.connect(&mut pf);
    assert_eq!(q, k.connect(&mut kf));
    assert_ne!(q, 0);
    assert_eq!(p.qso_of(&mut pf), q);
    assert_eq!(p.frame_path(q), k.frame_path(q));
    assert_eq!(p.frame_path(99), None);

    // all 256 byte values and the largest frame survive the pipe
    let data: Vec<u8> = (0..=255).collect();
    assert_eq!(p.ialloc(q, data.len()), k.ialloc(q, data.len()));
    p.send_frame(q, &data);
    k.send_frame(q, &data);
    for func in [stat::STATE, stat::UNACK, stat::MAX_FRAME, stat::TRIES, stat::FRACK] {
        assert_eq!(p.stat(func, q), k.stat(func, q), "stat {func}");
    }
    assert_eq!(p.get_i(q), Some(data));
    assert_eq!(p.get_i(q), None);
    p.cmd(cmd::I_ACK, q);

    p.set_monitor(true);
    k.set_monitor(true);
    assert!(p.monitor_active());
    assert!(p.send_ui("DL1XYZ-1", "SABM", "DB0ÄÖ".as_bytes()));
    assert!(k.send_ui("DL1XYZ-1", "SABM", "DB0ÄÖ".as_bytes()));
    let s = p.get_sabm("DL1XYZ-1");
    assert_eq!(s, k.get_sabm("DL1XYZ-1"));
    assert_ne!(s, 0);
    assert_eq!(p.frame_path(s), k.frame_path(s));
    let m: Option<KernelMonitor> = p.next_monitor();
    assert_eq!(m, k.next_monitor());
    assert_eq!(m.unwrap().text, "DB0ÄÖ".as_bytes());
    assert_eq!(p.next_monitor(), None);

    p.cmd(cmd::STOP_QSO, q);
    assert_eq!(p.stat(stat::STATE, q), 1);
    p.set_monitor(false);
    assert!(!p.monitor_active());
    p.exit();
    assert!(p.failure().is_none());
    // the helper has ended after Exit: the next call loses the kernel
    assert_eq!(p.version(), "");
    assert!(p.failure().is_some());
}

/// The helper started through the shell talks over named pipes, as the one with
/// administrator rights does (here without them: no UAC prompt).
#[cfg(windows)]
#[test]
fn named_pipes_carry_the_calls_too() {
    let mut p = ProxyKernel::spawn_elevated(&helper(), &["--fake"], false).expect("helper starts");
    let mut k = FakeKernel::default();
    assert!(p.failure().is_none());
    assert_eq!(p.version(), k.version());
    assert_eq!(p.channels(), k.channels());
    let (mut pf, _) = p.build_frame("DL1XYZ", "DB0ABC", 1);
    let (mut kf, _) = k.build_frame("DL1XYZ", "DB0ABC", 1);
    let q = p.connect(&mut pf);
    assert_eq!(q, k.connect(&mut kf));
    // all 256 byte values, both ways
    let data: Vec<u8> = (0..=255).collect();
    assert!(p.ialloc(q, data.len()));
    p.send_frame(q, &data);
    assert_eq!(p.get_i(q), Some(data));
    p.exit();
    assert!(p.failure().is_none());
    // the helper has ended after Exit: the next call loses the kernel
    assert_eq!(p.version(), "");
    assert!(p.failure().is_some());
}

/// A missing helper is reported as such on the way through the shell too.
#[cfg(windows)]
#[test]
fn missing_helper_through_the_shell() {
    let exe = std::path::Path::new("does-not-exist").join("paxon-flexnet.exe");
    let e = ProxyKernel::spawn_elevated(&exe, &["--fake"], false).err().unwrap();
    assert!(matches!(e.fault(), FlexFault::HelperNotFound(_)), "{e}");
}

fn startup() -> Startup {
    Startup {
        monitor: monitor::ENABLED | monitor::UNPROTO,
        own_calls: vec![vec!["DL1XYZ".into(), "DL1XYZ-1".into()]],
        restored: Vec::new(),
    }
}

fn open() -> (FlexnetDevice, Receiver<LinkEvent>) {
    let (tx, rx) = mpsc::channel();
    let d = FlexnetDevice::open_kernel(
        |_| Ok(ProxyKernel::spawn(&helper(), &["--fake"])?),
        startup(),
        LinkSink::new(move |e| tx.send(e).is_ok()),
        Timing::default(),
    );
    (d, rx)
}

/// Collects events until `pred` matches one (which is returned last).
fn until(rx: &Receiver<LinkEvent>, pred: impl Fn(&LinkEvent) -> bool) -> Vec<LinkEvent> {
    let end = Instant::now() + Duration::from_secs(10);
    let mut seen = Vec::new();
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(e) => {
                let hit = pred(&e);
                seen.push(e);
                if hit {
                    return seen;
                }
            }
            Err(_) => panic!("event not seen; got {seen:#?}"),
        }
    }
}

fn is_status(e: &LinkEvent, want: DeviceStatus) -> bool {
    matches!(e, LinkEvent::Device(DeviceEvent::Status { status, .. }) if *status == want)
}

fn connect(d: &FlexnetDevice, rx: &Receiver<LinkEvent>) -> u16 {
    assert!(d.command(LinkCommand::Connect {
        request: 1,
        port: devices::hostmode::RadioId::Port(3),
        path: "DB0ABC".into(),
        my_calls: vec!["DL1XYZ".into()],
        deadline: Instant::now() + Duration::from_secs(10),
    }));
    let ev = until(rx, |e| matches!(e, LinkEvent::Connected { .. }));
    let handle = ev
        .iter()
        .find_map(|e| match e {
            LinkEvent::ConnectResult { request: 1, result } => Some(result.clone()),
            _ => None,
        })
        .expect("connect result")
        .expect("connect ok")
        .0;
    assert_eq!(ev.last(), Some(&LinkEvent::Connected { handle, path: "DB0ABC 3".into() }));
    handle
}

#[test]
fn device_over_the_pipe() {
    let (mut d, rx) = open();
    let ev = until(&rx, |e| is_status(e, DeviceStatus::Ready));
    let ports = ev
        .iter()
        .find_map(|e| match e {
            LinkEvent::Info { ports, version, .. } => {
                assert_eq!(version, "PC/FlexNet Kernel Version 3.3h (Fake)");
                Some(ports.iter().map(|p| p.id.clone()).collect::<Vec<_>>())
            }
            _ => None,
        })
        .expect("Info");
    assert_eq!(ports, ["FLEX00", "FLEX03"]);

    let h = connect(&d, &rx);
    // the fake kernel echoes the text
    d.command(LinkCommand::Send { handle: h, data: b"hallo\r".to_vec() });
    until(&rx, |e| *e == LinkEvent::Data { handle: h, data: b"hallo\r".to_vec() });

    // an incoming connect, and the monitor shows the UI frame that triggered it
    d.command(LinkCommand::SendUi {
        port: devices::hostmode::RadioId::Port(0),
        dest: "SABM".into(),
        my_call: "DL1XYZ-1".into(),
        text: b"DB0IN".to_vec(),
    });
    let ev = until(&rx, |e| matches!(e, LinkEvent::Incoming { .. }));
    let LinkEvent::Incoming { handle: incoming, path, my_call, .. } = ev.last().unwrap().clone()
    else {
        unreachable!()
    };
    assert_eq!((path.as_str(), my_call.as_str()), ("DB0IN", "DL1XYZ-1"));
    d.command(LinkCommand::Accept { handle: incoming });
    until(&rx, |e| matches!(e, LinkEvent::Monitor(m) if m.dest == "SABM"));

    d.command(LinkCommand::Disconnect { handle: h, level: DiscLevel::End });
    until(&rx, |e| *e == LinkEvent::Disconnected { handle: h, reason: Reason::Normal, path: None });
    d.close(false);
    let rest: Vec<_> = rx.try_iter().collect();
    // the accepted link is ended on close, no error on the way
    assert!(rest.contains(&LinkEvent::Disconnected {
        handle: incoming,
        reason: Reason::Normal,
        path: None
    }));
    assert!(!rest.iter().any(|e| is_status(e, DeviceStatus::Error)));
    assert_eq!(rest.last(), Some(&LinkEvent::Device(DeviceEvent::Closed)));
}

/// A helper that dies is a hard device error: the links fail.
#[test]
fn helper_crash_is_a_device_error() {
    let (mut d, rx) = open();
    until(&rx, |e| is_status(e, DeviceStatus::Ready));
    let h = connect(&d, &rx);
    // the fake helper exits on a UI frame to CRASH
    d.command(LinkCommand::SendUi {
        port: devices::hostmode::RadioId::Port(0),
        dest: "CRASH".into(),
        my_call: "DL1XYZ".into(),
        text: Vec::new(),
    });
    let ev = until(&rx, |e| *e == LinkEvent::Device(DeviceEvent::Closed));
    let error = ev.iter().find_map(|e| match e {
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
            Some(detail.clone())
        }
        _ => None,
    });
    assert_eq!(error, Some(Detail::Flex(FlexFault::HelperCrashed("3".into()))));
    assert!(ev.contains(&LinkEvent::Disconnected {
        handle: h,
        reason: Reason::LinkFailure,
        path: None
    }));
    // the device thread has ended: commands are refused
    assert!(!d.command(LinkCommand::Disconnect { handle: h, level: DiscLevel::End }));
    d.close(false);
}

/// The errors of a helper without a kernel.
fn no_kernel(e: &FlexFault) -> bool {
    // (DllInitFailed: FlexNet is there, the test runs without administrator rights)
    matches!(
        e,
        FlexFault::DllNotFound(_)
            | FlexFault::Dll32Bit(_)
            | FlexFault::DllInitFailed(_)
            | FlexFault::Unavailable
    )
}

/// Without FlexNet the helper reports why it has no kernel, and ends. (Where FlexNet is
/// installed and the helper is a 32-bit build, the kernel starts.)
#[test]
fn real_mode_without_flexnet() {
    if let Err(e) = ProxyKernel::spawn(&helper(), &[]) {
        assert!(no_kernel(&e.fault()), "{e}");
    }
}

/// `FlexnetDevice::open` of a 64-bit Paxon goes through the helper (named by the environment
/// variable here); without FlexNet the device reports the helper's error.
#[cfg(all(windows, target_pointer_width = "64"))]
#[test]
fn open_uses_the_helper() {
    // SAFETY: no other test of this binary reads the environment variable
    unsafe { std::env::set_var(devices::flexnet::HELPER_ENV, helper()) };
    assert_eq!(devices::flexnet::helper_path(), helper());
    let (tx, rx) = mpsc::channel();
    let mut d = FlexnetDevice::open(startup(), LinkSink::new(move |e| tx.send(e).is_ok()));
    let ev = until(&rx, |e| {
        *e == LinkEvent::Device(DeviceEvent::Closed) || is_status(e, DeviceStatus::Ready)
    });
    if !is_status(ev.last().unwrap(), DeviceStatus::Ready) {
        let error = ev.iter().find_map(|e| match e {
            LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
                Some(detail.clone())
            }
            _ => None,
        });
        let error = error.expect("an error");
        assert!(matches!(&error, Detail::Flex(f) if no_kernel(f)), "{error}");
    }
    d.close(false);
}
