//! The messages of the interface as they go over the pipes, against recorded ones: extensions
//! are built apart from the program and keep the bytes of their time.

use std::collections::BTreeMap;
use std::path::PathBuf;

use paxon_addon::message::{End, Ending, Frame, FrameKind};
use paxon_addon::{FromAddon, ToAddon, Unit, VERSION};
use paxtypes::{ModemLevel, ModemStage, ModemView, SignalStats};

const HEADER: &str = "\
# The messages between the core and an extension as bytes in hex (direction, bytes). Every line
# must still be read by the current code; one that is not is a change that extensions built
# before cannot follow (raise paxon_addon::VERSION). Rewritten by:
# PAXON_BLESS=1 cargo test -p paxon-addon --test golden
";

fn to_addon() -> Vec<ToAddon> {
    let settings: BTreeMap<String, String> = [("speed".into(), "slow".into())].into();
    let calls = vec!["DL1XYZ".to_string(), "DL1XYZ-1".to_string()];
    vec![
        ToAddon::Hello { version: 1, settings, monitor: 22, calls: calls.clone() },
        ToAddon::Open,
        ToAddon::Closed,
        ToAddon::Sent,
        ToAddon::Others { hear: true, send: false },
        ToAddon::Connect { request: 7, path: "DB0ABC DB0XYZ".into(), my_call: "DL1XYZ".into() },
        ToAddon::Accept { handle: 1 },
        ToAddon::Refuse { handle: 1, text: b"busy\r".to_vec() },
        ToAddon::Disconnect { handle: 1, how: Ending::AfterData },
        ToAddon::Disconnect { handle: 1, how: Ending::Now },
        ToAddon::Disconnect { handle: 1, how: Ending::Forget },
        ToAddon::Send { handle: 1, data: b"Hello\r".to_vec() },
        ToAddon::Hold { handle: 1, on: true },
        ToAddon::SendUi {
            path: "BEACON".into(),
            my_call: "DL1XYZ".into(),
            text: b"Paxon\r".to_vec(),
        },
        ToAddon::Calls { calls },
        ToAddon::Monitor { flags: 2 },
        ToAddon::Ping {
            request: 8,
            my_call: "DL1XYZ".into(),
            path: "DB0ABC".into(),
            within: 60000,
        },
        ToAddon::View { request: 9 },
        ToAddon::Finish,
    ]
}

fn from_addon() -> Vec<FromAddon> {
    let view = ModemView {
        stage: ModemStage::Linked,
        width: "slow".into(),
        sent: Some(ModemLevel { level: 3, rate: 1200 }),
        spectrum: vec![0, 128, 255],
        points: vec![[64, -64]],
        ..ModemView::default()
    };
    let frame = Frame {
        source: "DL1XYZ".into(),
        target: "DB0ABC".into(),
        via: "DB0XYZ*".into(),
        kind: FrameKind::I,
        pid: 0xF0,
        sent: true,
        text: b"Hello\r".to_vec(),
    };
    let kinds = [FrameKind::Sabm, FrameKind::Ua, FrameKind::Disc, FrameKind::Ui, FrameKind::Test];
    let mut all = vec![
        FromAddon::Hello { version: 1, text: "slow".into(), error: None },
        FromAddon::Hello { version: 1, text: String::new(), error: Some("no licence".into()) },
        FromAddon::Heard,
        FromAddon::Channel { busy: true, free: false },
        FromAddon::ConnectResult { request: 7, handle: Some(1), busy: false },
        FromAddon::ConnectResult { request: 7, handle: None, busy: true },
        FromAddon::Connected { handle: 1, path: "DB0ABC DB0XYZ".into() },
        FromAddon::Incoming { handle: 1, path: "DB0ABC".into(), my_call: "DL1XYZ".into() },
        FromAddon::Disconnected { handle: 1, why: End::Normal },
        FromAddon::Disconnected { handle: 1, why: End::Busy },
        FromAddon::Disconnected { handle: 1, why: End::Failure },
        FromAddon::Data { handle: 1, data: b"Hello\r".to_vec() },
        FromAddon::Link { handle: 1, up: true, ending: false, waiting: 1000, wanted: 4096 },
        FromAddon::Pinged { request: 8, answered: Some(true) },
        FromAddon::Pinged { request: 8, answered: None },
        FromAddon::View { request: 9, view: Box::new(view) },
        FromAddon::Signal { signal: SignalStats { level: -12, ..SignalStats::default() } },
        FromAddon::Monitor { frame },
        FromAddon::Local { text: "level 3 sent".into() },
        FromAddon::Finished,
    ];
    all.extend(kinds.map(|kind| FromAddon::Monitor { frame: Frame { kind, ..Frame::default() } }));
    all
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn record() -> String {
    let mut text = format!("{HEADER}version {VERSION}\n");
    for m in to_addon() {
        text += &format!("to {}\n", hex(&Unit::Message(m).to_bytes().unwrap()));
    }
    for m in from_addon() {
        text += &format!("from {}\n", hex(&Unit::Message(m).to_bytes().unwrap()));
    }
    text + &format!(
        "from {}\n",
        hex(&Unit::<FromAddon>::Samples(vec![0.5, -1.0]).to_bytes().unwrap())
    )
}

fn golden_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden.txt")
}

#[test]
fn the_messages_are_the_recorded_ones() {
    let now = record();
    if std::env::var_os("PAXON_BLESS").is_some() {
        std::fs::write(golden_file(), &now).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(golden_file()).expect("tests/golden.txt");
    let recorded = recorded.replace("\r\n", "\n");
    assert!(recorded.contains(&format!("\nversion {VERSION}\n")), "PAXON_BLESS=1 records it");
    for line in recorded.lines() {
        let Some((direction, bytes)) = line.split_once(' ') else { continue };
        let bytes = if matches!(direction, "to" | "from") { unhex(bytes) } else { continue };
        let known = match direction {
            "to" => match Unit::read(&mut &bytes[..]).expect(line) {
                Some(Unit::Message(ToAddon::Unknown)) | None => false,
                Some(_) => true,
            },
            _ => match Unit::read(&mut &bytes[..]).expect(line) {
                Some(Unit::Message(FromAddon::Unknown)) | None => false,
                Some(_) => true,
            },
        };
        assert!(known, "no longer read; raise paxon_addon::VERSION: {line}");
    }
    assert!(recorded == now, "a compatible change; PAXON_BLESS=1 records it");
}

#[test]
fn a_message_of_a_later_version_is_passed_over() {
    #[derive(serde::Serialize)]
    #[serde(tag = "t")]
    enum Later {
        Dance { steps: u32 },
        Sent { when: u32 },
    }
    let read = |m: Later| {
        let bytes = Unit::Message(m).to_bytes().unwrap();
        Unit::<ToAddon>::read(&mut &bytes[..]).unwrap()
    };
    assert_eq!(read(Later::Dance { steps: 3 }), Some(Unit::Message(ToAddon::Unknown)));
    assert_eq!(read(Later::Sent { when: 3 }), Some(Unit::Message(ToAddon::Sent)));
}

#[test]
fn nonsense_is_an_error() {
    let read = |bytes: &[u8]| Unit::<FromAddon>::read(&mut &bytes[..]);
    assert_eq!(read(&[]).unwrap(), None);
    assert_eq!(read(&[9, 0, 0, 0, 0]).unwrap(), None);
    for bytes in [&b"Hello, world"[..], &[0; 8], &[2, 0, 0, 0, 7, 7], &[3, 0, 0, 0, 1, 1, 1]] {
        assert!(read(bytes).is_err(), "{bytes:?}");
    }
}
