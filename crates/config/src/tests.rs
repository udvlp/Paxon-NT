use super::*;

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
"L2"="1,2,3"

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
    assert!(!c.extended.high_color);
    assert!(c.extended.pgp.collect_public_keys);
    assert!(!c.extended.pgp.detailed_output);
    assert_eq!(c.extended.pgp.comment, "Paxon \"PGP\"");
    assert_eq!(c.extended.sid, Sid { send: false, hide_sent: true, hide_received: false });

    assert_eq!(c.my_calls.len(), 2);
    assert_eq!(c.my_calls[0], MyCall { call: "DL1ABC".into(), ssids: vec![0, 1, 15] });
    assert_eq!(c.my_calls[1], MyCall { call: "DB0XYZ".into(), ssids: vec![0] });

    assert_eq!(c.texts.greeting, "\nMoin %n!\n");
    assert_eq!(c.texts.end, "");
    assert_eq!(c.texts.info, "Info-Text\nZeile 2\n");
    assert_eq!(c.texts.news, "");

    assert!(c.remote_commands["dir"]);
    assert!(!c.remote_commands["sys"]);
    assert!(!c.remote_commands["cd"]);
    assert!(c.remote_commands["help"]);

    assert_eq!(c.sounds.len(), 2);
    assert_eq!(c.sounds["connected_out"].signal, Signal::Wave);
    assert_eq!(c.sounds["connected_out"].announcement, Announcement::Cw);
    assert!(c.sounds["connected_out"].wav_file.ends_with("Paxon Connected (outgoing).wav"));
    assert_eq!(c.sounds["ring"].signal, Signal::PcSpeaker);

    // 0, 1, 10, 2 as the registry lists them; the unknown class of 3 is dropped
    assert_eq!(c.devices.len(), 4);
    let DeviceKind::Kiss(k) = &c.devices[0].kind else { panic!("{:?}", c.devices[0]) };
    assert_eq!(k.port, "COM3");
    assert_eq!(k.baudrate, 19200);
    assert!(k.rts_cts && !k.full_duplex && !k.send_params);
    assert_eq!(
        (k.tx_delay, k.persistence, k.slot_time, k.tx_tail, k.kiss_port),
        (255, 64, 5, 2, 1)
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
    assert_eq!(s[0].link_state, vec!["1", "2", "3"]);

    let DeviceKind::Axudp(a) = &c.devices[1].kind else { panic!() };
    assert_eq!(a.host, "db0abc.example.org");
    assert_eq!((a.remote_port, a.local_port, a.keepalive), (10109, AXUDP_DEFAULT_PORT, 3600));
    assert_eq!(a.parameters, DEFAULT_AX25_PARAMETERS);

    assert_eq!(c.devices[2].kind, DeviceKind::Flexnet);
    let DeviceKind::HostmodeSerial(h) = &c.devices[3].kind else { panic!() };
    assert_eq!((h.port.as_str(), h.baudrate), ("COM4", 9600));
    assert_eq!(h.init, vec!["M ISUC", "Y 4", "\u{c4}"]);
    assert_eq!(h.deinit, vec!["JHOST0"]);

    let w = &c.windows.main;
    assert_eq!((w.x, w.y, w.width, w.height), (Some(-256), Some(16), Some(1024), Some(768)));
    assert_eq!(w.state, WindowState::Maximized);
    assert_eq!((w.input_height, w.monitor_height), (80, 64));
    assert_eq!(c.windows.device_status, Position { x: Some(100), y: Some(200) });

    let h = &c.history;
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
        c.state,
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
    assert_eq!(s, State { force_database_check: true, last_version: "4.0.0".into(), dirty: false });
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
l2 = "My=DL1ABC,\"Path=DB0ABC DB0XYZ\",VS=1"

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
    assert_eq!(c.texts.greeting, "\nMoin %n!\n");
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
            link_state: vec!["My=DL1ABC".into(), "Path=DB0ABC DB0XYZ".into(), "VS=1".into()],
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
        link_state: vec!["My=DL1ABC".into(), "S=00 41,42".into()],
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
    assert_eq!(c.history.own_callsigns, vec!["DL9XYZ"]);
    assert_eq!(c.files.receive, r"C:\Rx");
    assert_eq!(c.sounds.len(), 1);
    assert_eq!(c.sounds["channel_switch"].signal, Signal::Silence);
}

#[test]
fn save_and_load() {
    let dir = std::env::temp_dir().join(format!("paxon-config-test-{}", std::process::id()));
    let path = dir.join("sub").join(FILE_NAME);
    let mut c = Config::default();
    c.general.channels = 12;
    c.my_calls.push(MyCall { call: "DL1ABC".into(), ssids: vec![0, 7] });
    c.devices.push(Device::new(DeviceKind::Flexnet));
    c.devices.push(Device::new(DeviceKind::Kiss(TncSettings::default())));
    c.save(&path).unwrap();
    c.general.channels = 13;
    c.save(&path).unwrap();
    assert_eq!(Config::load(&path).unwrap(), c);
    let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from(FILE_NAME)]);
    assert_eq!(Config::load(&dir.join("missing.toml")).unwrap(), Config::default());
    std::fs::remove_dir_all(&dir).unwrap();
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
