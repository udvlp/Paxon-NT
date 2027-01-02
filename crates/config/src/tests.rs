use super::*;
use ax25::LinkSnapshot;

/// A .reg export as regedit writes it (CRLF, UTF-16LE with BOM); <CR> and <LF> stand for line
/// breaks inside values.
const SAMPLE: &str = r##"Windows Registry Editor Version 5.00

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon]
"GermanNamesImported"="1"
"HKLMImported"="1"
"Language"="EN"
"LastVersion"="3.7"
"ForceDatabaseCheck"="1"
"Dirty"="0"
"SplashScreen"="0"
"Monitor"="94"
"Font"="08x13"
"HighColor"="0"
"Timestamp"="1"
"IncomingConnects"="3"
"Channels"=dword:0000000a
"LocalEcho"="0"
"ConsoleRows"=dword:000007d0

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Colors]
"00"=dword:00102030
"12"=dword:00ffffff
"Custom"="FFFFFF,000000,7F0000"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Toolbar]
"Text"=dword:00000002

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\UI]
"Destination"="CQ"
"Port"="1"
"MyCall"="DL1ABC-1"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Folders]
"Receive"="D:\\Packet\\Empfang"
"Remote"="D:\\Packet\\Remote"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\PGP]
"CollectPublicKeys"="1"
"Comment"="Paxon \"PGP\""
"Key"="0123ABCD"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\SID]
"SendSID"="0"
"HideReceivedSID"="0"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\MyCalls]

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\MyCalls\DL1ABC]
"SSIDs"=dword:00008003

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\MyCalls\db0xyz]

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Texts\00]
"Text"="<CR>Moin %n!<CR>"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Texts\02]
"Text"="Info-Text<CR>Zeile 2<CR>"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Texts\01]

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Remotes]
"binmode"=dword:00000001
"DIR"=dword:00000001
"sys"=dword:00000000

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Sounds\01]
"Signal"=dword:00000003
"SignalWavFile"="C:\\Paxon\\Sound\\Default\\Paxon Connected (outgoing).wav"
"Announcement"=dword:00000003

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Sounds\06]
"Signal"=dword:00000002

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Devices\0]
@="TKissDevice"
"Port"="COM3"
"Baudrate"=dword:00004b00
"RtsCts"=dword:00000001
"TxDelay"=dword:0000012c
"Persistence"=dword:00000040
"SlotTime"=dword:00000005
"FullDuplex"=dword:00000000
"TxTail"=dword:00000002
"KissPort"=dword:00000001
"SendParams"=dword:00000000
"Parameters"="O 4<CR><LF>F 500"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Devices\0\5]
"C"="DB0ABC"
"R"="DB0ABC via DB0XYZ"
"M"="DL1ABC"
"A"=dword:00000001
"H"="DB0XYZ,\"DB0ABC 1\""
"K"=dword:00000002
"T"=dword:00000003
"S"=dword:00000001
"BinMode"=dword:00000002
"LocalEcho"=dword:00000000
"L2"="My=DL1ABC,\"Path=DB0ABC DB0XYZ\",VS=1,VR=2,VA=0,Srtt=3000,S=4142"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Devices\1]
@="TAxudpDevice"
"Host"="db0abc.example.org"
"RemotePort"=dword:0000277d
"LocalPort"=dword:00000000
"Keepalive"=dword:00002710

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Devices\10]
@="TFlexnetDevice"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Devices\2]
@="THostmodeSerialDevice"
"ComPort"=dword:00000004
"Baudrate"=dword:00002580
"Init"=hex:4d,20,49,53,55,43,00,59,20,34,00,c4,00,\
  72,65,73,74
"Deinit"=hex:4a,48,4f,53,54,30,00

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Devices\3]
@="TAgwpeDevice"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Windows\Main]
"X"=dword:ffffff00
"Y"=dword:00000010
"DX"=dword:00000400
"DY"=dword:00000300
"S"=dword:00000002
"InputHeight"=dword:00000050

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Windows\DeviceStatus]
"X"=dword:00000064
"Y"=dword:000000c8

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\History]
"OwnCallsign"="DL1ABC,DL1ABC-1"
"Station"="DB0ABC,#1,\"DB0XYZ v DB0ABC\",#2,DB0QRS"
"UI-Destination"="CQ,#1"
"SendTextBefore"="s test@dl<CR><LF>"

[HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon\Templates\SendTextAfter]
@="1"
"01"="NNNN<CR><LF>"
"00"="***end<CR><LF>"
"02"=""
"##;

fn sample_bytes() -> Vec<u8> {
    let text = SAMPLE.replace('\n', "\r\n").replace("<CR>", "\r").replace("<LF>", "\n");
    let mut b = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        b.extend_from_slice(&u.to_le_bytes());
    }
    b
}

#[test]
fn imports_every_group() {
    let c = Config::import_reg_bytes(&sample_bytes()).unwrap();

    let g = &c.general;
    assert_eq!(g.language, "EN");
    assert!(!g.splash_screen);
    assert_eq!(g.incoming_connects, IncomingConnect::Busy);
    assert_eq!(g.channels, 10);
    assert!(!g.local_echo);
    assert!(g.timestamp);
    assert_eq!(g.console_rows, 2000);

    assert_eq!(c.display.font_percent, 125);
    // $00102030 (BGR) is red 30, green 20, blue 10
    assert_eq!(c.display.colors.output_background, Color::Rgb(0x30, 0x20, 0x10));
    assert_eq!(c.display.colors.output_received, Color::Rgb(0, 0, 0x7F));
    assert_eq!(c.display.colors.monitor_local, Color::WHITE);
    assert_eq!(c.display.custom_colors, vec![Color::WHITE, Color::BLACK, Color::Rgb(0, 0, 0x7F)]);
    assert_eq!(c.display.toolbar_text, ToolbarText::Bottom);

    // 94 = status, information, information content, unproto, local
    let m = &c.monitor;
    assert!(m.status && m.information && m.information_content && m.unproto && m.local);
    assert!(!m.information_binary && !m.port);
    assert_eq!(c.monitor.ui_my_call, "DL1ABC-1");

    assert_eq!(c.files.receive, r"D:\Packet\Empfang");
    assert!(c.extended.pgp.collect_public_keys);
    assert!(!c.extended.pgp.detailed_output);
    assert_eq!(c.extended.pgp.comment, "Paxon \"PGP\"");
    assert_eq!(c.extended.sid, Sid { send: false, hide_sent: true, hide_received: false });

    assert_eq!(c.my_calls.len(), 2);
    assert_eq!(c.my_calls[0], MyCall { call: "DL1ABC".into(), ssids: vec![0, 1, 15] });
    assert_eq!(c.my_calls[1], MyCall { call: "DB0XYZ".into(), ssids: vec![0] });

    assert_eq!(c.texts.greeting.as_deref(), Some("\nMoin %n!\n"));
    // a key without a text: an empty one, not the program's
    assert_eq!(c.texts.end.as_deref(), Some(""));
    assert_eq!(c.texts.info, "Info-Text\nZeile 2\n");
    assert_eq!(c.texts.news, "");

    assert!(c.remote_commands["dir"]);
    assert!(!c.remote_commands["sys"]);
    assert!(!c.remote_commands["cd"]);
    assert!(c.remote_commands["help"]);

    assert_eq!(c.sounds.len(), 2);
    assert_eq!(c.sounds[&SoundEvent::ConnectedOut].signal, Signal::Wave);
    assert_eq!(c.sounds[&SoundEvent::ConnectedOut].announcement, Announcement::Cw);
    assert!(
        c.sounds[&SoundEvent::ConnectedOut].wav_file.ends_with("Paxon Connected (outgoing).wav")
    );
    assert_eq!(c.sounds[&SoundEvent::Ring].signal, Signal::PcSpeaker);

    // 0, 1, 10, 2 as the registry lists them; the unknown class of 3 is dropped
    assert_eq!(c.devices.len(), 4);
    let DeviceKind::Kiss(k) = &c.devices[0].kind else { panic!("{:?}", c.devices[0]) };
    assert_eq!(k.port, "COM3");
    assert_eq!(k.baudrate, 19200);
    assert!(k.rts_cts && !k.full_duplex && !k.send_params);
    assert_eq!(
        (k.tx_delay, k.persistence, k.slot_time, k.tx_tail, k.kiss_port),
        (255, 64, 5, 0, 1)
    );
    assert_eq!(k.parameters, "O 4\nF 500");
    let s = &c.devices[0].saved_connections;
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].handle, 5);
    assert_eq!(s[0].real_path, "DB0ABC via DB0XYZ");
    assert!(s[0].outgoing && !s[0].local_echo);
    assert_eq!(s[0].history, vec!["DB0XYZ", "DB0ABC 1"]);
    assert_eq!(
        (s[0].channel, s[0].station_type, s[0].binary_protocol),
        (Some(2), StationType::Box, Some(BinaryProtocol::AutoBin))
    );
    assert_eq!(
        s[0].link,
        Some(LinkSnapshot {
            my: "DL1ABC".into(),
            path: "DB0ABC DB0XYZ".into(),
            vs: 1,
            vr: 2,
            va: 0,
            srtt: 3000,
            send: vec![b"AB".to_vec()],
            ..LinkSnapshot::default()
        })
    );

    let DeviceKind::Axudp(a) = &c.devices[1].kind else { panic!() };
    assert_eq!(a.host, "db0abc.example.org");
    assert_eq!((a.remote_port, a.local_port, a.keepalive), (10109, AXUDP_DEFAULT_PORT, 3600));
    assert_eq!(a.parameters, DEFAULT_AX25_PARAMETERS);

    assert_eq!(c.devices[2].kind, DeviceKind::Flexnet(Default::default()));
    let DeviceKind::HostmodeSerial(h) = &c.devices[3].kind else { panic!() };
    assert_eq!((h.port.as_str(), h.baudrate), ("COM4", 9600));
    assert_eq!(h.init, vec!["M ISUC", "Y 4", "\u{c4}"]);
    assert_eq!(h.deinit, vec!["JHOST0"]);

    let w = &c.run.windows.main;
    assert_eq!((w.x, w.y, w.width, w.height), (Some(-256), Some(16), Some(1024), Some(768)));
    assert_eq!(w.state, WindowState::Maximized);
    assert_eq!((w.input_height, w.monitor_height), (80, 64));

    let h = &c.run.history;
    assert_eq!(h.own_callsigns, vec!["DL1ABC", "DL1ABC-1"]);
    assert_eq!(
        h.stations,
        vec![
            MruStation { call: "DB0ABC".into(), port: "1".into() },
            MruStation { call: "DB0XYZ v DB0ABC".into(), port: "2".into() },
            MruStation { call: "DB0QRS".into(), port: String::new() },
        ]
    );
    assert_eq!(h.ui_destinations, vec![MruStation { call: "CQ".into(), port: "1".into() }]);
    assert_eq!(h.send_text_before, "s test@dl\r\n");

    assert_eq!(c.templates.send_text_after.version, "1");
    assert_eq!(c.templates.send_text_after.items, vec!["***end\r\n", "NNNN\r\n"]);
    assert_eq!(c.templates.send_text_before, Templates::default().send_text_before);

    assert_eq!(
        c.run.state,
        State { dirty: false, force_database_check: true, last_version: "3.7".into() }
    );
}

#[test]
fn old_branches_add_what_is_missing() {
    use crate::reg::{RegKey, RegValue};
    let key = |pairs: &[(&str, &str)]| RegKey {
        values: pairs.iter().map(|(n, v)| (n.to_string(), RegValue::Sz(v.to_string()))).collect(),
        subkeys: Vec::new(),
    };
    let mut current = key(&[("Language", "EN")]);
    let hklm = key(&[("Language", "DE"), ("Channels", "4"), ("ConsoleRows", "100")]);
    let mut store = key(&[("Channels", "8")]);
    store.subkeys.push(("Devices".into(), key(&[("Count", "1")])));
    current.merge_old_branches(vec![(10, hklm.clone()), (20, store.clone())]);
    // the newest source first, then the older one adds what is still missing
    assert_eq!(current.string("Language"), Some("EN"));
    assert_eq!(current.string("Channels"), Some("8"));
    assert_eq!(current.string("ConsoleRows"), Some("100"));
    assert_eq!(current.key("Devices").and_then(|d| d.string("Count")), Some("1"));
    // done once: the marker stops it
    let mut done = key(&[("HKLMImported", "1")]);
    done.merge_old_branches(vec![(10, hklm)]);
    assert_eq!(done.string("Channels"), None);
}

#[test]
fn another_version_checks_the_database() {
    let mut s = State { last_version: "3.8.3034".into(), ..State::default() };
    s.started("3.8.3034");
    assert!(!s.force_database_check);
    s.started("4.0.0");
    assert_eq!(
        s,
        State { force_database_check: true, last_version: "4.0.0".into(), ..State::default() }
    );
    // the first start
    let mut s = State::default();
    s.started("4.0.0");
    assert!(s.force_database_check);
}

#[test]
fn toml_round_trip() {
    let c = Config::import_reg_bytes(&sample_bytes()).unwrap();
    let text = c.to_toml().unwrap();
    assert!(text.contains("type = \"kiss\""), "{text}");
    assert!(text.contains("output_background = \"#302010\""), "{text}");
    assert!(text.contains("output_status = "), "{text}");
    assert!(text.contains("station_type = \"box\""), "{text}");
    assert!(text.contains("binary_protocol = \"autobin\""), "{text}");
    assert!(text.contains("port = \"COM4\""), "{text}");
    assert_eq!(Config::from_toml(&text).unwrap(), c);
    let d = Config::default();
    assert_eq!(Config::from_toml(&d.to_toml().unwrap()).unwrap(), d);
}

/// Values as settings files of earlier versions wrote them.
const EARLIER_FORMAT: &str = r##"
[display.colors]
output_background = "$80000005"
output_connstat = "#00007F"

[texts]
greeting = "\rMoin %n!\r"
info = "Zeile 1\r\nZeile 2\r"

[[devices]]
type = "kiss"
port = "COM3"
parameters = "O 4\r\nF 500"

[[devices.saved_connections]]
handle = 5
path = "DB0ABC"
channel = 2
station_type = 3
bin_mode = 5
local_echo = false
l2 = "My=DL1ABC,\"Path=DB0ABC DB0XYZ\",VS=1,VR=0,VA=0,Srtt=2000,S=41,R="

[[devices.saved_connections]]
handle = 6
channel = -1
station_type = 9
bin_mode = 3

[[devices]]
type = "hostmode_serial"
com_port = 4
baudrate = 9600
init = ["T 25"]

[[devices]]
type = "hostmode_serial"
com_port = 1
port = "/dev/ttyUSB0"

[[devices]]
type = "hostmode_serial"
"##;

#[test]
fn earlier_format_loads() {
    let c = Config::from_toml(EARLIER_FORMAT).unwrap();
    assert_eq!(c.display.colors.output_background, Color::System(5));
    assert_eq!(c.display.colors.output_status, Color::Rgb(0, 0, 0x7F));
    assert_eq!(c.texts.greeting.as_deref(), Some("\nMoin %n!\n"));
    assert_eq!(c.texts.info, "Zeile 1\nZeile 2\n");

    let DeviceKind::Kiss(k) = &c.devices[0].kind else { panic!("{:?}", c.devices[0]) };
    assert_eq!(k.parameters, "O 4\nF 500");
    let s = &c.devices[0].saved_connections;
    assert_eq!(
        s[0],
        SavedConnection {
            handle: 5,
            path: "DB0ABC".into(),
            channel: Some(2),
            station_type: StationType::Box,
            binary_protocol: Some(BinaryProtocol::Didadit),
            local_echo: false,
            link: Some(LinkSnapshot {
                my: "DL1ABC".into(),
                path: "DB0ABC DB0XYZ".into(),
                vs: 1,
                srtt: 2000,
                send: vec![b"A".to_vec()],
                received: vec![Vec::new()],
                ..LinkSnapshot::default()
            }),
            ..SavedConnection::default()
        }
    );
    // -1: no channel; unknown numbers: unknown
    assert_eq!(
        (s[1].channel, s[1].station_type, s[1].binary_protocol),
        (None, StationType::Unknown, None)
    );

    let port = |i: usize| match &c.devices[i].kind {
        DeviceKind::HostmodeSerial(h) => h.clone(),
        d => panic!("{d:?}"),
    };
    assert_eq!(
        port(1),
        HostmodeSerialSettings {
            port: "COM4".into(),
            baudrate: 9600,
            init: vec!["T 25".into()],
            ..HostmodeSerialSettings::default()
        }
    );
    assert_eq!(port(2).port, "/dev/ttyUSB0");
    assert_eq!(port(3), HostmodeSerialSettings::default());

    // written again in the current form only
    let text = c.to_toml().unwrap();
    for old in ["$8", "output_connstat", "bin_mode", "l2 =", "com_port", "station_type = 3"] {
        assert!(!text.contains(old), "{old} in {text}");
    }
    for line in text.lines().filter(|l| l.starts_with("greeting") || l.starts_with("parameters")) {
        assert!(!line.contains("\\r"), "{line}");
    }
    assert!(text.contains("output_background = \"window\""), "{text}");
    assert!(text.contains("binary_protocol = \"didadit\""), "{text}");
    assert_eq!(Config::from_toml(&text).unwrap(), c);
}

/// The layer 2 state of a saved connection as the lines of 4.0.4036 and before is read as
/// the table of now; lines that describe no link are dropped.
#[test]
fn link_state_lines_are_read() {
    let text = r#"version = 1

[[devices]]
type = "kiss"

[[devices.saved_connections]]
handle = 1
link_state = ["My=DL1ABC", "Path=DB0ABC", "VS=2", "VR=0", "VA=1", "Srtt=900", "S=41", "S=42"]

[[devices.saved_connections]]
handle = 2
link_state = ["My=DL1ABC", "VS=x"]
"#;
    let c = Config::from_toml(text).unwrap();
    let s = &c.devices[0].saved_connections;
    assert_eq!(
        s[0].link,
        Some(LinkSnapshot {
            my: "DL1ABC".into(),
            path: "DB0ABC".into(),
            vs: 2,
            vr: 0,
            va: 1,
            srtt: 900,
            send: vec![b"A".to_vec(), b"B".to_vec()],
            ..LinkSnapshot::default()
        })
    );
    assert_eq!((s[1].handle, &s[1].link), (2, &None));
    let again = c.to_toml().unwrap();
    assert!(
        !again.contains("link_state") && again.contains("[devices.saved_connections.link]"),
        "{again}"
    );
}

#[test]
fn current_format_round_trip() {
    let mut c = Config::default();
    c.texts.info = "Zeile 1\nZeile 2\n".into();
    c.display.custom_colors = vec![Color::Rgb(1, 2, 3), Color::System(25)];
    let mut d = Device::new(DeviceKind::HostmodeSerial(HostmodeSerialSettings {
        port: "/dev/ttyUSB0".into(),
        ..HostmodeSerialSettings::default()
    }));
    d.saved_connections.push(SavedConnection {
        handle: 1,
        channel: Some(3),
        station_type: StationType::Convers,
        binary_protocol: Some(BinaryProtocol::Text),
        charset: Charset::Auto,
        utf8: true,
        link: Some(LinkSnapshot {
            my: "DL1ABC".into(),
            path: "DB0ABC".into(),
            vs: 100,
            vr: 1,
            va: 98,
            srtt: 2500,
            modulo_128: true,
            window: 32,
            info: 256,
            send: vec![vec![0, 0x41], Vec::new()],
            received: vec![b"x".to_vec()],
            segments: Some((vec![1, 2], 0xF0, 3)),
        }),
        ..SavedConnection::default()
    });
    d.saved_connections.push(SavedConnection { handle: 2, ..SavedConnection::default() });
    c.devices.push(d);
    let text = c.to_toml().unwrap();
    assert!(text.contains("\"system-25\""), "{text}");
    assert!(text.contains("station_type = \"convers\""), "{text}");
    assert_eq!(Config::from_toml(&text).unwrap(), c);
}

#[test]
fn missing_values_get_defaults() {
    let c = Config::from_toml(
        "[general]\nchannels = 99\n\n[[devices]]\ntype = \"axudp\"\nhost = \"x\"\n",
    )
    .unwrap();
    // clamped to MAX_CHANNELS
    assert_eq!(c.general.channels, 40);
    assert!(c.general.local_echo);
    assert_eq!(c.devices.len(), 1);
    assert_eq!(
        c.devices[0].kind,
        DeviceKind::Axudp(AxudpSettings { host: "x".into(), ..AxudpSettings::default() })
    );
    assert_eq!(c.texts, Texts::default());
    assert_eq!(c.sounds, default_sounds());
    assert_eq!(c.remote_commands.len(), REMOTE_COMMANDS.len());
}

#[test]
fn normalize_closes_the_gaps() {
    let mut text = String::from(
        "my_calls = [{ call = \" dl1abc \", ssids = [3] }]\n\n\
         [display]\ncustom_colors = [",
    );
    text.push_str(&"\"#010203\", ".repeat(40));
    text.push_str(
        "]\n\n[windows.main]\ninput_height = -5\nmonitor_height = -1\n\n\
         [[devices]]\ntype = \"hostmode_serial\"\nport = \"COM1\"\nbaudrate = 4294967295\n\n\
         [[devices]]\ntype = \"hostmode_serial\"\nport = \"COM2\"\nbaudrate = 0\n",
    );
    let c = Config::from_toml(&text).unwrap();
    assert_eq!(c.my_calls, vec![MyCall { call: "DL1ABC".into(), ssids: vec![3] }]);
    assert_eq!(c.display.custom_colors.len(), MAX_CUSTOM_COLORS);
    assert_eq!((c.run.windows.main.input_height, c.run.windows.main.monitor_height), (0, 0));
    let bauds: Vec<u32> = c
        .devices
        .iter()
        .map(|d| match &d.kind {
            DeviceKind::HostmodeSerial(h) => h.baudrate,
            k => panic!("{k:?}"),
        })
        .collect();
    assert_eq!(bauds, [4_000_000, 50]);
}

#[test]
fn empty_registry_gives_defaults() {
    let c = from_registry_tree(&reg::RegKey::default());
    assert_eq!(c, Config::default());
}

#[test]
fn devices_in_registry_order() {
    // listed out of order on purpose: the import sorts as the registry enumerates
    let mut s = String::from("Windows Registry Editor Version 5.00\n\n");
    for n in [2, 11, 0, 10, 1, 3, 12] {
        s.push_str(&format!(
            "[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Devices\\{n}]\n\
             @=\"TAxudpDevice\"\n\"Host\"=\"h{n}\"\n\n"
        ));
    }
    let c = Config::import_reg_bytes(s.as_bytes()).unwrap();
    let hosts: Vec<&str> = c
        .devices
        .iter()
        .map(|d| match &d.kind {
            DeviceKind::Axudp(a) => a.host.as_str(),
            k => panic!("{k:?}"),
        })
        .collect();
    assert_eq!(hosts, ["h0", "h1", "h10", "h11", "h12", "h2", "h3"]);
}

#[test]
fn at_most_32_devices() {
    let mut s = String::from("Windows Registry Editor Version 5.00\n\n");
    for n in 0..40 {
        s.push_str(&format!(
            "[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Devices\\{n}]\n@=\"TFlexnetDevice\"\n\n"
        ));
    }
    let c = Config::import_reg_bytes(s.as_bytes()).unwrap();
    assert_eq!(c.devices.len(), 32);
}

#[test]
fn registry_order_ignores_case() {
    use std::cmp::Ordering::*;
    assert_eq!(import::registry_order("10", "2"), Less);
    assert_eq!(import::registry_order("a", "B"), Less);
    assert_eq!(import::registry_order("b", "A"), Greater);
    // '_' (0x5F) sorts after the letters in upper case, as in the registry
    assert_eq!(import::registry_order("_", "z"), Greater);
}

#[test]
fn german_names_before_3_0() {
    let s = "Windows Registry Editor Version 5.00\n\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon]\n\"Sprache\"=\"NL\"\n\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Geraete\\0]\n@=\"2\"\n\"Anschluss\"=dword:00000003\n\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Verlauf]\n\"Eigenes Rufzeichen\"=\"DL9XYZ\"\n\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Ordner]\n\"Empfang\"=\"C:\\\\Rx\"\n\n\
[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon\\Klaenge\\17]\n\"Signal\"=dword:00000001\n";
    let c = Config::import_reg_bytes(s.as_bytes()).unwrap();
    assert_eq!(c.general.language, "NL");
    let DeviceKind::HostmodeSerial(h) = &c.devices[0].kind else { panic!() };
    assert_eq!(h.port, "COM3");
    assert_eq!(c.run.history.own_callsigns, vec!["DL9XYZ"]);
    assert_eq!(c.files.receive, r"C:\Rx");
    assert_eq!(c.sounds.len(), 1);
    assert_eq!(c.sounds[&SoundEvent::ChannelSwitch].signal, Signal::Silence);
}

#[test]
fn save_and_load() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = dir.join("sub").join(FILE_NAME);
    let mut c = Config::default();
    c.general.channels = 12;
    c.my_calls.push(MyCall { call: "DL1ABC".into(), ssids: vec![0, 7] });
    c.devices.push(Device::new(DeviceKind::Flexnet(Default::default())));
    c.devices.push(Device::new(DeviceKind::Kiss(TncSettings::default())));
    c.save(&path).unwrap();
    c.general.channels = 13;
    c.save(&path).unwrap();
    assert_eq!(Config::load(&path).unwrap(), c);
    let mut names: Vec<_> = portable::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    // the settings and the run state of the window and the core, no temporary file
    let files = [CLIENT_STATE_FILE_NAME, CLIENT_FILE_NAME, FILE_NAME, STATE_FILE_NAME];
    assert_eq!(names, files.map(std::ffi::OsString::from));
    assert_eq!(Config::load(&dir.join("missing.toml")).unwrap(), Config::default());
}

#[test]
fn default_path_in_config_dir() {
    if let Some(p) = Config::default_path() {
        assert!(p.ends_with(FILE_NAME));
        let folder = p.parent().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
        assert_eq!(folder, "paxon");
    }
}

#[test]
fn templates_of_another_version_get_the_missing_built_in_ones() {
    let defaults = vec!["***end\r\n".to_string(), "NNNN\r\n".to_string(), "73\r\n".to_string()];
    let mut list = TemplateList { version: String::new(), items: vec!["***END\r\n".into()] };
    assert!(list.merge_defaults(&defaults));
    assert_eq!(list.items, vec!["***END\r\n", "NNNN\r\n", "73\r\n"]);
    assert_eq!(list.version, TEMPLATES_VERSION);
    // once merged, removed ones stay removed
    list.items.remove(1);
    assert!(!list.merge_defaults(&defaults));
    assert_eq!(list.items, vec!["***END\r\n", "73\r\n"]);
}

/// A settings file as the versions before the `version` value wrote it (format 0, in its
/// last form).
const FORMAT_0_FILE: &str = include_str!("../testdata/paxon-format0.toml");

/// Existing settings files load as before; writing them again adds the version and the
/// settings added since (with their defaults), drops those removed since (`high_color`, the
/// place of the device status window) and changes nothing else.
#[test]
fn a_file_without_version_is_written_back_with_the_version_only() {
    assert!(!FORMAT_0_FILE.contains('\r'), "the file has LF line ends");
    let c = Config::from_toml(FORMAT_0_FILE).unwrap();
    let head = "# Paxon settings\n\n";
    let expected = FORMAT_0_FILE
        .replacen(head, &format!("{head}version = 1\n\n"), 1)
        .replacen(
            "font_percent = 125\n",
            "appearance = \"system\"\nfont_percent = 125\nmodern_font = true\n",
            1,
        )
        .replacen("[extended]\nhigh_color = false\n\n", "", 1)
        .replacen("[windows.device_status]\nx = 100\ny = 200\n\n", "", 1)
        .replacen(
            "port = false\nui_",
            "port = false\nfilter_calls = \"\"\nfilter_port = \"\"\nui_",
            1,
        )
        .replacen(
            "splash_screen = false\n",
            "splash_screen = false\ncore_keep_running = false\nmore_windows = false\n\
             ask_at_exit = true\n",
            1,
        )
        // (TXTAIL is no setting any more)
        .replacen("tx_tail = 2\n", "tx_tail = 0\n", 1)
        .replacen(
            "\n[[devices]]\n",
            "\n[notifications]\nconnected_in = true\nring = true\n\n[[devices]]\n",
            1,
        )
        .replacen(
            "link_state = [\n    \"My=DL1ABC\",\n    \"Path=DB0ABC\",\n    \"VS=1\",\n    \"VR=0\",\n    \
             \"VA=0\",\n    \"Srtt=2000\",\n    \"S=41\",\n]\n",
            "\n[devices.saved_connections.link]\nmy = \"DL1ABC\"\npath = \"DB0ABC\"\nvs = 1\n\
             vr = 0\nva = 0\nsrtt = 2000\nmodulo_128 = false\nsend = [\"41\"]\nreceived = []\n",
            1,
        );
    assert_ne!(expected, FORMAT_0_FILE);
    assert_eq!(c.to_toml().unwrap(), expected);
    // what it holds, in a few places
    assert_eq!(c.version, CURRENT_VERSION);
    assert_eq!(c.general.channels, 10);
    assert_eq!(c.texts.greeting.as_deref(), Some("\nHallo %n...\n"));
    assert_eq!(c.run.history.send_text_before, "s test@dl\r\n");
    assert_eq!(c.templates.send_text_after.items, vec!["***end\r\n", "NNNN\r\n"]);
    assert_eq!(c.devices.len(), 4);
    assert_eq!(c.devices[0].saved_connections[0].channel, Some(2));
    // the tolerant reader takes the same, and the written file reads as itself
    let l = Config::from_toml_tolerant(FORMAT_0_FILE).unwrap();
    assert_eq!((&l.value, l.warnings.as_slice()), (&c, &[][..]));
    assert_eq!(Config::from_toml(&expected).unwrap(), c);
    assert_eq!(Config::from_toml_tolerant(&expected).unwrap().value, c);
}

#[test]
fn a_cr_in_a_current_text_is_kept() {
    let current = "version = 1\n\n[texts]\ninfo = \"A\\nB\\rC\"\n";
    let c = Config::from_toml(current).unwrap();
    assert_eq!(c.texts.info, "A\nB\rC");
    let again = Config::from_toml(&c.to_toml().unwrap()).unwrap();
    assert_eq!(again.texts.info, "A\nB\rC");
    assert_eq!(Config::from_toml_tolerant(current).unwrap().value, c);
    // only a file of format 0 has lines ending in CR
    let c = Config::from_toml("[texts]\ninfo = \"A\\nB\\rC\"\n").unwrap();
    assert_eq!(c.texts.info, "AB\nC");
}

/// The current format is read as it is written: what format 0 wrote in another way is no
/// value of it.
#[test]
fn the_current_format_has_no_earlier_forms() {
    for old in [
        "[display.colors]\noutput_background = \"$80000005\"\n",
        "[[devices]]\ntype = \"kiss\"\n[[devices.saved_connections]]\nstation_type = 3\n",
        "[[devices]]\ntype = \"kiss\"\n[[devices.saved_connections]]\nchannel = -1\n",
    ] {
        assert!(Config::from_toml(old).is_ok(), "{old}");
        let current = format!("version = 1\n{old}");
        assert!(matches!(Config::from_toml(&current), Err(Error::Parse(_))), "{old}");
    }
}

#[test]
fn a_newer_file_is_refused_or_read_as_far_as_known() {
    let text = "version = 2\nfuture = true\n\n[general]\nchannels = 12\nmode = \"new\"\n";
    assert!(matches!(Config::from_toml(text), Err(Error::Newer(2))));
    let l = Config::from_toml_tolerant(text).unwrap();
    assert_eq!(l.value.general.channels, 12);
    assert_eq!(l.value.version, CURRENT_VERSION);
    // told apart from values that could not be read: the caller must not write the file
    assert_eq!(l.newer, Some(2));
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    let l = Config::from_toml_tolerant("version = 2\n\n[general]\nchannels = \"x\"\n").unwrap();
    let sections: Vec<&str> = l.warnings.iter().map(|w| w.section.as_str()).collect();
    assert_eq!((l.newer, sections), (Some(2), vec!["general.channels"]));
    // a number no format will ever have is a newer one all the same
    let l = Config::from_toml_tolerant("version = 99999999999\n").unwrap();
    assert_eq!(l.newer, Some(u32::MAX));
    assert_eq!(Config::from_toml_tolerant("version = 1\n").unwrap().newer, None);
    assert_eq!(Config::from_toml_tolerant("").unwrap().newer, None);
}

/// A version that is no number from 0 on tells nothing about the format: the file is not
/// read at all rather than read as a format guessed.
#[test]
fn a_version_that_is_no_format_is_an_error() {
    for bad in ["version = \"x\"", "version = -1", "version = 1.5", "version = true"] {
        let text = format!("{bad}\n\n[texts]\ninfo = \"A\\rB\"\n");
        for result in
            [Config::from_toml(&text).map(drop), Config::from_toml_tolerant(&text).map(drop)]
        {
            let Err(Error::Parse(e)) = result else { panic!("{bad}: no error") };
            assert!(e.to_string().contains("version"), "{bad}: {e}");
        }
    }
}

/// A file of the current format saved by an editor with CR LF line ends: the texts and the
/// layer 2 parameters have lines ending in LF, as those of a file with LF line ends.
#[test]
fn cr_lf_line_ends_of_a_current_file_are_lf() {
    let lf = "version = 1\n\n[texts]\ngreeting = \"\"\"\nHello\nyou\n\"\"\"\ninfo = '''\nA\nB'''\n\
        text_0 = \"x\\r\\ny\\rz\"\n\n\
        [[devices]]\ntype = \"kiss\"\nparameters = \"\"\"\nO 7\nF 300\"\"\"\n\n\
        [[devices]]\ntype = \"axudp\"\nparameters = \"O 1\\r\\nN 2\"\n";
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(crlf.matches("\r\n").count(), lf.matches('\n').count());
    let strict = |t: &str| Config::from_toml(t).unwrap();
    let tolerant = |t: &str| {
        let l = Config::from_toml_tolerant(t).unwrap();
        assert!(l.warnings.is_empty(), "{:?}", l.warnings);
        l.value
    };
    let readers: [&dyn Fn(&str) -> Config; 2] = [&strict, &tolerant];
    for reader in readers {
        let c = reader(&crlf);
        assert_eq!(c.texts.greeting.as_deref(), Some("Hello\nyou\n"));
        assert_eq!(c.texts.info, "A\nB");
        // written as an escape, CR LF is a line end too; a CR alone stays
        assert_eq!(c.texts.text_0, "x\ny\rz");
        let parameters: Vec<&str> = c
            .devices
            .iter()
            .map(|d| match &d.kind {
                DeviceKind::Kiss(t) => t.parameters.as_str(),
                DeviceKind::Axudp(a) => a.parameters.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(parameters, ["O 7\nF 300", "O 1\nN 2"]);
        assert_eq!(c, reader(lf));
    }
}

const ONE_BAD_VALUE: &str = r##"version = 1

[general]
language = "EN"
channels = -1
timestamp = true

[display]
font_percent = 150

[display.colors]
output_sent = "red"
input_new = "#010203"

[monitor]
port = false

[sounds.fanfare]
signal = "wave"

[sounds.ring]
signal = "wave"
wav_file = "r.wav"

[sounds.tx]
signal = "trumpet"

[windows]
main = 5

[state]
last_version = "4.0.4003"
"##;

#[test]
fn one_bad_value_keeps_the_rest() {
    // all or nothing for the strict reader
    assert!(matches!(Config::from_toml(ONE_BAD_VALUE), Err(Error::Parse(_))));
    let Loaded { value: c, warnings, .. } = Config::from_toml_tolerant(ONE_BAD_VALUE).unwrap();
    let sections: Vec<&str> = warnings.iter().map(|w| w.section.as_str()).collect();
    assert_eq!(
        sections,
        [
            "general.channels",
            "display.colors.output_sent",
            "sounds.fanfare",
            "sounds.tx",
            "windows.main"
        ]
    );
    assert!(warnings.iter().all(|w| !w.error.is_empty() && !w.error.contains('\n')));
    assert!(warnings[1].error.contains("red"), "{}", warnings[1]);
    assert_eq!(
        warnings[1].to_string(),
        format!("display.colors.output_sent: {}", warnings[1].error)
    );
    // the value that cannot be read has its default, its neighbours are taken
    let d = Config::default();
    assert_eq!(c.general.channels, d.general.channels);
    assert_eq!(c.general.language, "EN");
    assert!(c.general.timestamp);
    assert_eq!(c.display.font_percent, 150);
    assert_eq!(c.display.colors.output_sent, d.display.colors.output_sent);
    assert_eq!(c.display.colors.input_new, Color::Rgb(1, 2, 3));
    assert!(!c.monitor.port);
    // a sound that cannot be read and one of an event there is not are none; the defaults do
    // not come back for the others
    assert_eq!(c.sounds.keys().collect::<Vec<_>>(), [&SoundEvent::Ring]);
    assert_eq!(c.run.windows, d.run.windows);
    assert_eq!(c.run.state.last_version, "4.0.4003");
    // sections of another kind than expected
    let l = Config::from_toml_tolerant("general = 1\ndevices = \"x\"\nsounds = []\n").unwrap();
    let sections: Vec<&str> = l.warnings.iter().map(|w| w.section.as_str()).collect();
    assert_eq!(sections, ["general", "sounds", "devices"]);
    assert_eq!(l.value, d);
    // only what is no TOML is an error
    assert!(matches!(Config::from_toml_tolerant("[general\n"), Err(Error::Parse(_))));
}

/// A device of a kind that is gone (Linux kernel AX.25, up to 4.0.4048) is left out and named;
/// the others stay.
#[test]
fn a_device_of_a_kind_that_is_gone_is_left_out() {
    let text = "version = 1\n\n[[devices]]\ntype = \"kernel\"\ninterface = \"ax0\"\n\n\
                [[devices]]\ntype = \"flexnet\"\n";
    let l = Config::from_toml_tolerant(text).unwrap();
    assert_eq!(l.value.devices, [Device::new(DeviceKind::Flexnet(Default::default()))]);
    assert_eq!(l.warnings.len(), 1, "{:?}", l.warnings);
}

/// A soundmodem as the settings file holds it; a mode it does not have becomes 1200 baud, that
/// of 300 baud there was before Robust Packet R300; the numbers are limited.
#[test]
fn soundmodem_in_the_file() {
    let text = "version = 1\n\n[[devices]]\ntype = \"soundmodem\"\ninput = \"USB Audio\"\n\
        baudrate = 2400\nptt = \"cm108\"\ngpio = 12\nlevel = 0\n";
    let c = Config::from_toml(text).unwrap();
    let DeviceKind::Soundmodem(s) = &c.devices[0].kind else { panic!("{:?}", c.devices) };
    assert_eq!((s.input.as_str(), s.ptt, s.tx_delay), ("USB Audio", PttMethod::Cm108, 30));
    let mut kind = c.devices[0].kind.clone();
    kind.normalize();
    let DeviceKind::Soundmodem(n) = &kind else { unreachable!() };
    assert_eq!((n.baudrate, n.gpio, n.level), (1200, 8, 1));
    let old = SoundmodemSettings { baudrate: 300, ..Default::default() };
    let mut kind = DeviceKind::Soundmodem(old);
    kind.normalize();
    assert!(matches!(kind, DeviceKind::Soundmodem(s) if s.baudrate == 200));
    let mut c2 = Config::default();
    c2.devices.push(Device::new(DeviceKind::Soundmodem(SoundmodemSettings::default())));
    let back = Config::from_toml(&c2.to_toml().unwrap()).unwrap();
    assert_eq!(back.devices, c2.devices);
}

/// Two soundmodems on one sound card, for two transceivers: the channels are in the file only
/// where they are chosen, and each modem keeps a number of its own, whatever comes and goes.
#[test]
fn soundmodems_on_one_card() {
    let text = "version = 1\n[[devices]]\ntype = \"soundmodem\"\ninput = \"USB\"\n\
        [[devices]]\ntype = \"soundmodem\"\ninput = \"USB\"\ninput_channel = \"right\"\n\
        output_channel = \"right\"\n[[devices]]\ntype = \"soundmodem\"\n";
    let mut c = Config::from_toml(text).unwrap();
    c.normalize();
    let modems = |c: &Config| {
        let modem = |d: &Device| match &d.kind {
            DeviceKind::Soundmodem(s) => (s.number, s.input_channel, s.output_channel),
            k => panic!("{k:?}"),
        };
        c.devices.iter().map(modem).collect::<Vec<_>>()
    };
    let (left, right) = (SoundChannel::Left, SoundChannel::Right);
    assert_eq!(modems(&c), [(0, left, None), (2, right, Some(right)), (0, left, None)]);
    let file = c.settings_toml().unwrap();
    assert_eq!(file.matches("put_channel").count(), 2, "{file}");
    assert_eq!(file.matches("number = ").count(), 1, "{file}");
    assert_eq!(Config::from_toml(&file).unwrap().devices, c.devices);
    // the first goes, the second keeps its number; a new one takes the free one
    c.devices.remove(0);
    let usb = SoundmodemSettings { input: "USB".into(), ..Default::default() };
    for _ in 0..2 {
        c.devices.push(Device::new(DeviceKind::Soundmodem(usb.clone())));
    }
    c.normalize();
    assert_eq!(modems(&c).iter().map(|m| m.0).collect::<Vec<_>>(), [2, 0, 0, 3]);
}

#[test]
fn agwpe_device_in_the_file() {
    let text = "version = 1\n[[devices]]\ntype = \"agwpe\"\nhost = \"pi.local\"\n\
        port = 0\nradio_port = 0\nuser = \"dl1abc\"\npassword = \"a#b\"\n";
    let c = Config::from_toml(text).unwrap();
    let mut kind = c.devices[0].kind.clone();
    kind.normalize();
    let DeviceKind::Agwpe(a) = &kind else { panic!("{:?}", c.devices) };
    assert_eq!((a.host.as_str(), a.port, a.radio_port), ("pi.local", 8000, 1));
    assert_eq!((a.user.as_str(), a.password.as_str()), ("dl1abc", "a#b"));
    let mut c2 = Config::default();
    c2.devices.push(Device::new(kind));
    let back = Config::from_toml(&c2.to_toml().unwrap()).unwrap();
    assert_eq!(back.devices, c2.devices);
}

#[test]
fn srp_device_in_the_file() {
    let text = "version = 1\n[[devices]]\ntype = \"srp\"\nport = \"COM3\"\nkiss_port = 99\n";
    let c = Config::from_toml(text).unwrap();
    let mut kind = c.devices[0].kind.clone();
    kind.normalize();
    let DeviceKind::Srp(t) = &kind else { panic!("{:?}", c.devices) };
    assert_eq!((t.port.as_str(), t.kiss_port), ("COM3", 15));
    let mut c2 = Config::default();
    c2.devices.push(Device::new(kind));
    let file = c2.to_toml().unwrap();
    assert_eq!(Config::from_toml(&file).unwrap().devices, c2.devices);
}

#[test]
fn tnc7multi_device_in_the_file() {
    let text = "version = 1\n[[devices]]\ntype = \"tnc7multi\"\nport = \"COM5\"\nrate = 9601\n\
        modulation = 5000\ntx_filter = 99\nmute = 300\ntx_delay = 200\n";
    let c = Config::from_toml(text).unwrap();
    let mut kind = c.devices[0].kind.clone();
    kind.normalize();
    let want = Tnc7multiSettings {
        port: "COM5".into(),
        modulation: 2200,
        tx_filter: 15,
        mute: 255,
        tx_delay: 51,
        ..Default::default()
    };
    assert_eq!(kind, DeviceKind::Tnc7multi(want));
    let mut c2 = Config::default();
    c2.devices.push(Device::new(kind));
    let file = c2.to_toml().unwrap();
    assert_eq!(Config::from_toml(&file).unwrap().devices, c2.devices);
}

#[test]
fn ipkiss_device_in_the_file() {
    let text = "version = 1\n[[devices]]\ntype = \"ipkiss\"\nhost = \" 192.168.44.4 \"\n\
        remote_port = 0\nlocal_port = 10093\ntx_delay = 999\ncrc = false\n[[devices]]\ntype = \"ipkiss\"\n";
    let c = Config::from_toml(text).unwrap();
    let mut kind = c.devices[0].kind.clone();
    kind.normalize();
    let DeviceKind::Ipkiss(i) = &kind else { panic!("{:?}", c.devices) };
    assert_eq!((i.host.as_str(), i.tx_delay), ("192.168.44.4", 255));
    assert_eq!((i.remote_port, i.local_port), (93, 10093));
    assert!(!i.crc && !i.axip);
    assert_eq!(c.devices[1].kind, DeviceKind::Ipkiss(IpkissSettings::default()));
    let mut c2 = Config::default();
    c2.devices.push(Device::new(kind));
    let file = c2.to_toml().unwrap();
    assert_eq!(Config::from_toml(&file).unwrap().devices, c2.devices);
}

#[test]
fn axip_device_in_the_file() {
    let text = "version = 1\n[[devices]]\ntype = \"axip\"\nhost = \" db0xyz.de \"\n\
        keepalive = 9999\n[[devices]]\ntype = \"axip\"\n";
    let c = Config::from_toml(text).unwrap();
    let mut kind = c.devices[0].kind.clone();
    kind.normalize();
    let DeviceKind::Axip(a) = &kind else { panic!("{:?}", c.devices) };
    assert_eq!((a.host.as_str(), a.keepalive), ("db0xyz.de", AXUDP_MAX_KEEPALIVE));
    assert_eq!(c.devices[1].kind, DeviceKind::Axip(AxipSettings::default()));
    let mut c2 = Config::default();
    c2.devices.push(Device::new(kind));
    let file = c2.to_toml().unwrap();
    assert_eq!(Config::from_toml(&file).unwrap().devices, c2.devices);
}

/// PaxNet, the node: a device of its own kind, its texts with several lines.
#[test]
fn node_device_in_the_file() {
    let text = "version = 1\n[[devices]]\ntype = \"node\"\ncall = \" db0abc\"\nssid_low = 7\n\
        ssid_high = 2\nports_off = [\"KISSCOM3\"]\nblocked = [\"DL9*\", \" \"]\ntimeout = 99999\n";
    let c = Config::from_toml(text).unwrap();
    let mut kind = c.devices[0].kind.clone();
    kind.normalize();
    let DeviceKind::Node(n) = &mut kind else { panic!("{:?}", c.devices) };
    assert_eq!((n.call.as_str(), n.ssid_low, n.ssid_high), ("DB0ABC", 7, 7));
    assert_eq!((n.timeout, n.connects), (24 * 60, 16));
    assert_eq!((n.ports_off.len(), n.blocked.len()), (1, 1));
    let calls: Vec<String> = n.calls().iter().map(|c| c.to_string()).collect();
    assert_eq!(calls, ["DB0ABC-7"]);
    n.info = "eins\nzwei \"drei\"\n".into();
    // no callsign, or one with an SSID: none
    for bad in ["", "DB0ABC-1", "DB0ABCD"] {
        assert!(NodeSettings { call: bad.into(), ..n.clone() }.calls().is_empty(), "{bad}");
    }
    let mut c2 = Config::default();
    c2.devices.push(Device::new(kind));
    let back = Config::from_toml(&c2.to_toml().unwrap()).unwrap();
    assert_eq!(back.devices, c2.devices);
}

/// The neighbours, NET/ROM and the sysop of PaxNet: a file without them, limits, and back.
#[test]
fn node_settings_for_the_net() {
    let mut n = NodeSettings::default();
    n.normalize();
    assert_eq!(n, NodeSettings::default());
    assert_eq!((n.horizon, n.nodes_minutes, n.alias.as_str()), (3000, 60, ""));
    assert!(n.links.is_empty() && n.sysop().is_none());
    for (horizon, limited) in [(0, 16), (16, 16), (5000, 5000), (99_999, 5000)] {
        n.horizon = horizon;
        n.normalize();
        assert_eq!(n.horizon, limited);
    }
    for (alias, taken) in [(" bln 1", "BLN1"), ("#berlin7", "#BERLI"), ("ä\r", "")] {
        n.alias = alias.into();
        n.normalize();
        assert_eq!(n.alias, taken);
    }
    n.nodes_minutes = 100_000;
    n.links = vec!["2 DB0XYZ".into(), "  ".into(), "1 DB0ABC DB0DIG NETROM 192".into()];
    n.shared = vec!["1 2".into(), String::new()];
    n.search = vec!["1 DB0DIG".into()];
    n.closed_ports = vec!["AXUDP10093".into()];
    n.find_ports = vec!["KISSCOM3".into()];
    n.netrom_ports = vec!["AXUDP10093".into()];
    n.dama_ports = vec!["KISSCOM3".into()];
    n.only_ports = vec!["KISSCOM3".into(), " ".into()];
    n.port_numbers = vec!["3 KISSCOM3".into(), "".into(), "100 X".into(), "x Y".into()];
    // too short a password lets nobody in, but stays to be seen
    n.sysop_password = "x".repeat(19);
    n.normalize();
    assert_eq!((n.nodes_minutes, n.links.len(), n.shared.len()), (24 * 60, 2, 1));
    assert_eq!((n.sysop(), n.sysop_password.len()), (None, 19));
    assert_eq!(n.only_ports.len(), 1);
    assert_eq!(n.numbered_ports().collect::<Vec<_>>(), [(3, "KISSCOM3")]);
    // a name with a space in it, and a number that another had
    n.set_port_number("AXUDP10093 Nord", 3);
    assert_eq!((n.port_number("AXUDP10093 Nord"), n.port_number("KISSCOM3")), (Some(3), None));
    n.sysop_password = "ä".repeat(300);
    n.normalize();
    assert_eq!(n.sysop().map(|p| p.chars().count()), Some(200));
    let mut c = Config::default();
    c.devices.push(Device::new(DeviceKind::Node(n)));
    let back = Config::from_toml(&c.to_toml().unwrap()).unwrap();
    assert_eq!(back.devices, c.devices);
    // it runs with a callsign and switched on only
    assert!(!c.runs_paxnet());
    if let DeviceKind::Node(n) = &mut c.devices[0].kind {
        n.call = "DB0ABC".into();
    }
    assert!(c.runs_paxnet());
    c.devices[0].disabled = true;
    assert!(!c.runs_paxnet());
}

#[test]
fn unknown_device_type_is_skipped_and_reported() {
    // entries that cannot be read at all: no table, a kind not known, no kind
    let text = "version = 1\nmy_calls = [{ call = \"DL1ABC\" }, 7]\n\n\
        [[devices]]\ntype = \"kiss\"\nport = \"COM3\"\n\n\
        [[devices]]\ntype = \"tfwin\"\nhost = \"localhost\"\n\n\
        [[devices]]\nhost = \"x\"\n\n\
        [[devices]]\ntype = \"flexnet\"\n";
    assert!(Config::from_toml(text).is_err());
    let Loaded { value: c, warnings, .. } = Config::from_toml_tolerant(text).unwrap();
    let kinds: Vec<&DeviceKind> = c.devices.iter().map(|d| &d.kind).collect();
    assert!(matches!(kinds[..], [DeviceKind::Kiss(_), DeviceKind::Flexnet(_)]), "{kinds:?}");
    assert_eq!(c.my_calls, vec![MyCall { call: "DL1ABC".into(), ssids: vec![0] }]);
    let sections: Vec<&str> = warnings.iter().map(|w| w.section.as_str()).collect();
    assert_eq!(sections, ["my_calls[2]", "devices[2]", "devices[3]"]);
    assert!(warnings[1].error.contains("tfwin"), "{}", warnings[1]);
}

const BAD_VALUES_IN_LISTS: &str = r##"version = 1
my_calls = [{ call = "DL1ABC", ssids = [1, 300, 2] }, { call = 7, ssids = [3] }]

[display]
font_percent = 150
custom_colors = ["#010203", "red", "#040506"]

[history]
own_callsigns = ["DL1ABC", 5]

[[history.stations]]
call = "DB0AAA"
port = "AXUDP10093"

[[history.stations]]
call = "DB0BBB"
port = 3

[[history.stations]]
call = "DB0CCC"

[[devices]]
type = "kiss"
port = "COM3"
baudrate = "fast"
tx_delay = 30

[[devices.saved_connections]]
handle = 1
path = "DB0AAA"
station_type = "box"

[[devices.saved_connections]]
handle = 2
path = "DB0BBB"
station_type = "repeater"
history = ["V=1", 2, "N=3"]
channel = 4

[[devices]]
type = "axudp"
host = "example.org"
saved_connections = [{ handle = 3, path = "DB0CCC" }, "x", { handle = "y", path = "DB0DDD" }]

[[devices]]
type = "flexnet"
"##;

/// A value of a list entry that cannot be read costs that value, not the entry: the devices
/// after it keep their port numbers, a saved connection stays.
#[test]
fn one_bad_value_of_a_list_entry_keeps_the_entry() {
    assert!(Config::from_toml(BAD_VALUES_IN_LISTS).is_err());
    let Loaded { value: c, warnings, .. } =
        Config::from_toml_tolerant(BAD_VALUES_IN_LISTS).unwrap();
    let mut sections: Vec<&str> = warnings.iter().map(|w| w.section.as_str()).collect();
    sections.sort_unstable();
    assert_eq!(
        sections,
        [
            "devices[1].baudrate",
            "devices[1].saved_connections[2].history[2]",
            "devices[1].saved_connections[2].station_type",
            "devices[2].saved_connections[2]",
            "devices[2].saved_connections[3].handle",
            "display.custom_colors[2]",
            "history.own_callsigns[2]",
            "history.stations[2].port",
            "my_calls[1].ssids[2]",
            "my_calls[2].call",
        ]
    );
    assert!(warnings.iter().all(|w| !w.error.is_empty() && !w.error.contains('\n')));
    let unknown = warnings.iter().find(|w| w.section.ends_with("station_type")).unwrap();
    assert!(unknown.error.contains("repeater"), "{unknown}");
    // sections: the list without the entry, the entry without the value
    assert_eq!(c.display.font_percent, 150);
    assert_eq!(c.display.custom_colors, [Color::Rgb(1, 2, 3), Color::Rgb(4, 5, 6)]);
    assert_eq!(c.run.history.own_callsigns, ["DL1ABC"]);
    let station = |call: &str, port: &str| MruStation { call: call.into(), port: port.into() };
    assert_eq!(
        c.run.history.stations,
        [station("DB0AAA", "AXUDP10093"), station("DB0BBB", ""), station("DB0CCC", "")]
    );
    assert_eq!(
        c.my_calls,
        [
            MyCall { call: "DL1ABC".into(), ssids: vec![1, 2] },
            MyCall { call: String::new(), ssids: vec![3] }
        ]
    );
    // every device is there, in its place
    let [kiss, axudp, flexnet] = &c.devices[..] else { panic!("{:?}", c.devices) };
    let DeviceKind::Kiss(t) = &kiss.kind else { panic!("{kiss:?}") };
    let d = TncSettings::default();
    assert_eq!((t.port.as_str(), t.baudrate, t.tx_delay), ("COM3", d.baudrate, 30));
    let saved = &kiss.saved_connections;
    assert_eq!(saved.len(), 2);
    assert_eq!((saved[0].handle, saved[0].station_type), (1, StationType::Box));
    assert_eq!((saved[1].handle, saved[1].path.as_str()), (2, "DB0BBB"));
    assert_eq!(saved[1].station_type, StationType::Unknown);
    assert_eq!(saved[1].history, ["V=1", "N=3"]);
    assert_eq!(saved[1].channel, Some(4));
    let DeviceKind::Axudp(a) = &axudp.kind else { panic!("{axudp:?}") };
    assert_eq!(a.host, "example.org");
    let saved: Vec<(u32, &str)> =
        axudp.saved_connections.iter().map(|s| (s.handle, s.path.as_str())).collect();
    assert_eq!(saved, [(3, "DB0CCC"), (0, "DB0DDD")]);
    assert_eq!(flexnet.kind, DeviceKind::Flexnet(Default::default()));
    // what was taken is a file without anything to report
    let again = Config::from_toml_tolerant(&c.to_toml().unwrap()).unwrap();
    assert_eq!((again.value, again.warnings), (c, vec![]));
}

/// Greeting, end and the send templates have no text of a language until one is set: the
/// program puts in its own, in the language it has then.
#[test]
fn defaults_do_not_depend_on_language() {
    let c = Config::default();
    assert_eq!((c.texts.greeting.as_deref(), c.texts.end.as_deref()), (None, None));
    assert_eq!(c.templates, Templates::default());
    assert!(c.templates.send_text_before.items.is_empty());
    assert!(c.templates.send_text_after.items.is_empty());
    assert_eq!(c.templates.send_text_after.version, "", "the built-in ones are still to come");
    let text = c.to_toml().unwrap();
    for word in ["greeting", "\nend =", "Hallo", "Hello", "rubrik"] {
        assert!(!text.contains(word), "{word} in {text}");
    }
    let again = Config::from_toml(&text).unwrap();
    assert_eq!(again, c);
    // a text that is set stays, also an empty one
    let mut c = Config::default();
    c.texts.set(TextKind::Greeting, Some(String::new()));
    c.texts.set(TextKind::End, Some("73\n".into()));
    c.texts.set(TextKind::Info, Some("Info\n".into()));
    c.texts.set(TextKind::Key0, Some("Taste 0\n".into()));
    assert_eq!(
        (c.texts.get(TextKind::Greeting), c.texts.get(TextKind::End), c.texts.get(TextKind::Info)),
        (Some(""), Some("73\n"), Some("Info\n"))
    );
    assert_eq!(
        (c.texts.get(TextKind::News), c.texts.get(TextKind::Key0)),
        (Some(""), Some("Taste 0\n"))
    );
    assert_eq!(c.texts.text_0, "Taste 0\n");
    assert_eq!(Config::from_toml(&c.to_toml().unwrap()).unwrap(), c);
    c.texts.set(TextKind::Greeting, None);
    c.texts.set(TextKind::Info, None);
    assert_eq!((c.texts.get(TextKind::Greeting), c.texts.get(TextKind::Info)), (None, Some("")));
    // the old settings without a greeting of their own: none here either
    let old = from_registry_tree(&reg::RegKey::default());
    assert_eq!((old.texts.greeting, old.texts.end), (None, None));
    assert!(old.templates.send_text_before.items.is_empty());
}

/// Sounds and remote commands that were all removed do not come back as the defaults.
#[test]
fn emptied_maps_stay_empty() {
    let mut c = Config::default();
    c.sounds.clear();
    c.remote_commands.clear();
    c.my_calls.clear();
    let text = c.to_toml().unwrap();
    let again = Config::from_toml(&text).unwrap();
    assert!(again.sounds.is_empty() && again.remote_commands.is_empty(), "{text}");
    assert_eq!(again, c);
    assert_eq!(Config::from_toml_tolerant(&text).unwrap().value, c);
    // a file without them has the defaults
    let d = Config::from_toml("version = 1\n").unwrap();
    assert_eq!(d.sounds, default_sounds());
    assert_eq!(d.remote_commands, default_remote_commands());
}

/// Pseudo-random numbers for the tests below (xorshift64).
struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Arbitrary bytes are no .reg file or some .reg file, never a panic.
#[test]
fn reg_file_parser_survives_arbitrary_bytes() {
    let mut rng = XorShift(0x9E37_79B9_7F4A_7C15);
    let sample = sample_bytes();
    let ansi = SAMPLE.replace("<CR>", "\r").replace("<LF>", "\n").into_bytes();
    // the characters the format is made of, to get past its first lines
    let alphabet = b"[]\\\"=@:,;-\r\n \t0123456789abcdefhHKxdwor()\0\xff\xfe";
    for round in 0..4000 {
        let bytes: Vec<u8> = match round % 4 {
            0 => (0..rng.below(300)).map(|_| rng.next() as u8).collect(),
            1 => (0..rng.below(300)).map(|_| alphabet[rng.below(alphabet.len())]).collect(),
            // a real file, cut off and with some bytes changed
            n => {
                let source = if n == 2 { &sample } else { &ansi };
                let mut b = source[..rng.below(source.len() + 1)].to_vec();
                for _ in 0..rng.below(8) {
                    if !b.is_empty() {
                        let at = rng.below(b.len());
                        b[at] = alphabet[rng.below(alphabet.len())];
                    }
                }
                b
            }
        };
        if let Ok(file) = RegFile::parse(&bytes)
            && let Some(tree) = file.paxon_branch()
        {
            let _ = from_registry_tree(&tree);
        }
        let _ = Config::import_reg_bytes(&bytes);
    }
}

#[test]
fn comma_text_parser_survives_arbitrary_text() {
    let mut rng = XorShift(0x2545_F491_4F6C_DD1D);
    let alphabet = ['"', ',', ' ', '\t', '\0', '\r', '\n', 'a', '#', '\u{1}', 'ä', '\u{10000}'];
    for round in 0..4000 {
        let text: String = if round % 2 == 0 {
            (0..rng.below(40)).map(|_| alphabet[rng.below(alphabet.len())]).collect()
        } else {
            let bytes: Vec<u8> = (0..rng.below(60)).map(|_| rng.next() as u8).collect();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let items = delphi::comma_text::parse(&text);
        assert!(items.len() <= text.chars().count() + 1, "{text:?}");
        // every item is made of the text's characters
        assert!(items.iter().all(|i| i.chars().all(|c| text.contains(c))), "{text:?}");
    }
}

#[test]
fn legacy_ssids_normalized_on_load() {
    let text = r#"
[monitor]
ui_my_call = "DG1FAZ-$F"

[history]
own_callsigns = ["DG1FAZ-+3", "DG1FAZ-2"]
stations = [{ call = "DB0ABC--0 DB0XY-03", port = "" }]
ui_destinations = [{ call = "CQ-16", port = "" }]
"#;
    let c = Config::from_toml(text).unwrap();
    assert_eq!(c.monitor.ui_my_call, "DG1FAZ-15");
    assert_eq!(c.run.history.own_callsigns, ["DG1FAZ-3", "DG1FAZ-2"]);
    assert_eq!(c.run.history.stations[0].call, "DB0ABC-0 DB0XY-3");
    assert_eq!(c.run.history.ui_destinations[0].call, "CQ-16", "invalid before: unchanged");
    let t = Config::from_toml_tolerant(text).unwrap();
    assert_eq!(t.value, c);
}

/// Entries of the lists that are one once their SSIDs are normalized are one entry: the
/// newest (first) stays at its place.
#[test]
fn history_entries_that_become_one_are_one() {
    let text = r#"
[history]
own_callsigns = ["DG1FAZ-2", "DG1FAZ-$F", "DG1FAZ-02", "DG1FAZ-15"]
stations = [{ call = "DB0ABC-03", port = "1" }, { call = "DB0XYZ", port = "" }, { call = "DB0ABC-3", port = "2" }]
ui_destinations = [{ call = "CQ--0", port = "" }, { call = "CQ-0", port = "3" }]
"#;
    for c in [Config::from_toml(text).unwrap(), Config::from_toml_tolerant(text).unwrap().value] {
        assert_eq!(c.run.history.own_callsigns, ["DG1FAZ-2", "DG1FAZ-15"]);
        let calls: Vec<_> =
            c.run.history.stations.iter().map(|s| (s.call.as_str(), s.port.as_str())).collect();
        assert_eq!(calls, [("DB0ABC-3", "1"), ("DB0XYZ", "")]);
        assert_eq!(c.run.history.ui_destinations.len(), 1);
        assert_eq!(c.run.history.ui_destinations[0].port, "");
    }
}

/// Every core has its own lists of the connect dialog; those of a file from before go to the
/// first core the window runs on.
#[test]
fn every_core_has_its_own_last_connects() {
    let text = r#"
[history]
own_callsigns = ["DG1FAZ-2"]
stations = [{ call = "DB0ABC", port = "1" }]
send_text_before = "s test"
"#;
    let mut c = Config::from_toml(text).unwrap();
    let h = &mut c.run.history;
    h.go_to_core("pi:7040");
    assert_eq!(h.stations[0].call, "DB0ABC", "from before: of the first core");
    h.go_to_core("");
    assert!(h.stations.is_empty() && h.own_callsigns.is_empty() && h.ui_destinations.is_empty());
    assert_eq!(h.send_text_before, "s test", "not of a core");
    h.stations.push(MruStation { call: "DB0XYZ".into(), port: "2".into() });
    // kept in the file, read either way
    let kept = c.to_toml().unwrap();
    assert_eq!(Config::from_toml(&kept).unwrap(), c);
    let loaded = Config::from_toml_tolerant(&kept).unwrap();
    assert_eq!((&loaded.value, loaded.warnings.len()), (&c, 0));
    let mut h = loaded.value.run.history;
    h.go_to_core("");
    assert_eq!(h.stations[0].call, "DB0XYZ", "the same core: nothing changes");
    h.go_to_core("pi:7040");
    assert_eq!((h.stations[0].call.as_str(), h.own_callsigns[0].as_str()), ("DB0ABC", "DG1FAZ-2"));
    assert_eq!(h.cores.keys().collect::<Vec<_>>(), [""]);
}

/// The checksum of a KISS TNC is written only when set; a port it leaves no room for has none.
#[test]
fn kiss_checksum() {
    let read = |lines: &str| {
        let c = Config::from_toml(&format!("[[devices]]\ntype = \"kiss\"\n{lines}")).unwrap();
        let DeviceKind::Kiss(t) = &c.devices[0].kind else { panic!("{c:?}") };
        (t.kiss_checksum, c.to_toml().unwrap().contains("kiss_checksum"))
    };
    assert_eq!(read(""), (KissChecksum::None, false));
    assert_eq!(read("kiss_checksum = \"smack\"\nkiss_port = 7\n"), (KissChecksum::Smack, true));
    assert_eq!(read("kiss_checksum = \"rmnc\"\n"), (KissChecksum::Rmnc, true));
    assert_eq!(read("kiss_checksum = \"smack\"\nkiss_port = 8\n"), (KissChecksum::None, false));
    // ACKMODE only without one
    let ack = |text: &str| {
        let c = Config::from_toml(&format!("[[devices]]\ntype = \"kiss\"\n{text}")).unwrap();
        let DeviceKind::Kiss(t) = &c.devices[0].kind else { panic!("KISS") };
        (t.kiss_ack, c.to_toml().unwrap().contains("kiss_ack"))
    };
    assert_eq!(ack(""), (false, false));
    assert_eq!(ack("kiss_ack = true\n"), (true, true));
    assert_eq!(ack("kiss_ack = true\nkiss_checksum = \"smack\"\n"), (false, false));
}

/// The lines into KISS and out of it are written only when set, and limited.
#[test]
fn kiss_lines() {
    let read = |lines: &str| {
        let c = Config::from_toml(&format!("[[devices]]\ntype = \"kiss\"\n{lines}")).unwrap();
        let DeviceKind::Kiss(t) = &c.devices[0].kind else { panic!("{c:?}") };
        (t.clone(), c.to_toml().unwrap())
    };
    let (t, toml) = read("");
    assert!(t.kiss_init.is_empty() && !t.kiss_leave && t.kiss_exit.is_empty());
    assert!(["kiss_init", "kiss_leave", "kiss_exit"].iter().all(|k| !toml.contains(k)), "{toml}");
    let set =
        "kiss_init = [\"KISS ON\", \"\", \"RESTART\"]\nkiss_leave = true\nkiss_exit = [\"X\"]\n";
    let (t, toml) = read(set);
    assert_eq!(t.kiss_init, ["KISS ON", "", "RESTART"]);
    assert_eq!((t.kiss_leave, t.kiss_exit.as_slice()), (true, &["X".to_string()][..]));
    assert_eq!(Config::from_toml(&toml).unwrap().devices[0].kind, DeviceKind::Kiss(t));
    let (t, _) =
        read(&format!("kiss_init = [{}]\n", format!("\"{}\",", "ä".repeat(300)).repeat(40)));
    assert_eq!((t.kiss_init.len(), t.kiss_init[0].chars().count()), (32, 256));
}

/// TR-3c: files without the setting receive automatically as before; the choice is kept.
#[test]
fn auto_receive_defaults_to_always() {
    let c = Config::from_toml("[files]\nreceive = \"x\"\n").unwrap();
    assert_eq!(c.files.auto_receive, AutoReceive::Always);
    for a in [AutoReceive::Always, AutoReceive::NotBoxOrDigi, AutoReceive::Never] {
        let mut c = Config::default();
        c.files.auto_receive = a;
        assert_eq!(Config::from_toml(&c.to_toml().unwrap()).unwrap().files.auto_receive, a);
    }
    let c = Config::from_toml("[files]\nauto_receive = \"not_box_or_digi\"\n").unwrap();
    assert_eq!(c.files.auto_receive, AutoReceive::NotBoxOrDigi);
}

/// The settings of the hostmode TNC stand beside those of the modem, not in a table of their own.
#[test]
fn pactor_device_in_the_file() {
    let text = "version = 1\n[[devices]]\ntype = \"pactor\"\nport = \"pxdragon-lan:3000\"\n\
        packet_rate = \"R600\"\ntx_delay = 99999\ninit = [\"O 4\"]\n\
        [[devices]]\ntype = \"pactor\"\npacket_rate = \"R5\"\nlisten = false\nbaudrate = 1\n";
    assert_eq!(crate::unknown_keys(text).unwrap(), Vec::<String>::new());
    let wrong = "[[devices]]\ntype = \"pactor\"\npackets = 1\n";
    assert_eq!(crate::unknown_keys(wrong).unwrap().len(), 1);
    let mut c = Config::from_toml(text).unwrap();
    c.devices.iter_mut().for_each(|d| d.kind.normalize());
    let want = PactorSettings {
        modem: HostmodeSerialSettings {
            port: "pxdragon-lan:3000".into(),
            init: vec!["O 4".into()],
            ..Default::default()
        },
        packet_rate: "R600".into(),
        tx_delay: 30_000,
        listen: true,
    };
    assert_eq!(c.devices[0].kind, DeviceKind::Pactor(want));
    let modem = HostmodeSerialSettings { baudrate: 50, ..Default::default() };
    let want = PactorSettings { modem, listen: false, ..Default::default() };
    assert_eq!(c.devices[1].kind, DeviceKind::Pactor(want));
    let file = c.to_toml().unwrap();
    assert_eq!(Config::from_toml(&file).unwrap().devices, c.devices);
}
