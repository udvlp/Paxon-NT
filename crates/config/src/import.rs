//! Mapping of the registry branch of the earlier Paxon (Delphi), HKCU\Software\Ulf
//! Haueisen\Paxon, to Config, with the same value names, defaults and fallbacks as Paxon 3.x
//! reads them.
//!
//! The registry stores flags as "1"/"0" strings (REG_SZ) or as DWORDs, enumerations as their
//! ordinal, lists as comma lists, colours as BGR values ($00BBGGRR), texts with CR line ends and
//! the AX.25 parameters with CR LF; the code below converts each value where it reads it.

use crate::color::Color;
use crate::comma_text;
use crate::migrate;
use crate::reg::RegKey;
use crate::settings::*;

/// Monitor (REG_SZ): the switches as a decimal bit mask.
const MONITOR_STATUS: u32 = 2;
const MONITOR_INFORMATION: u32 = 4;
const MONITOR_INFORMATION_CONTENT: u32 = 8;
const MONITOR_UNPROTO: u32 = 16;
const MONITOR_LOCAL: u32 = 64;
const MONITOR_INFORMATION_BINARY: u32 = 128;
const MONITOR_PORT: u32 = 256;
/// The mask of a new installation, also used for the old value 1.
const MONITOR_DEFAULT: u32 = MONITOR_STATUS
    | MONITOR_INFORMATION
    | MONITOR_INFORMATION_CONTENT
    | MONITOR_UNPROTO
    | MONITOR_LOCAL
    | MONITOR_PORT;

/// Builds the settings from a copy of the Paxon branch.
pub fn from_registry_tree(source: &RegKey) -> Config {
    let mut root = source.clone();
    import_german_names(&mut root);
    let r = &root;
    let empty = RegKey::default();
    let key = |path: &str| r.key(path).unwrap_or(&empty);

    let mut c = Config::default();

    // general: Language (REG_SZ; before 3.0 "Sprache"), IncomingConnects (REG_SZ "1".."3"),
    // LocalEcho, Timestamp, SplashScreen (REG_SZ "1"/"0"), ConsoleRows, Channels (REG_DWORD)
    let g = &mut c.general;
    g.language = match r.string("Language") {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => r.string_or_empty("Sprache"),
    };
    g.incoming_connects = match r.string("IncomingConnects") {
        Some("2") => IncomingConnect::Ignore,
        Some("3") => IncomingConnect::Busy,
        _ => IncomingConnect::Accept,
    };
    g.local_echo = r.string_bool("LocalEcho", true);
    g.console_rows = r.dword("ConsoleRows").unwrap_or(g.console_rows);
    g.channels = r.dword("Channels").unwrap_or(g.channels);
    g.timestamp = r.string_bool("Timestamp", false);
    g.splash_screen = r.string_bool("SplashScreen", true);

    // display: \Colors\"00".."12" (REG_DWORD BGR, in the order of Colors::as_array),
    // \Colors\Custom (REG_SZ, comma list of hex BGR values), \Toolbar\Text (REG_DWORD 0..2)
    c.display.font_percent = font_percent(r);
    let mut colors = c.display.colors.as_array();
    let colors_key = key("Colors");
    for (i, slot) in colors.iter_mut().enumerate() {
        if let Some(v) = colors_key.dword(&format!("{i:02}")) {
            *slot = Color::from_bgr_value(v);
        }
    }
    c.display.colors = Colors::from_array(colors);
    c.display.custom_colors = comma_text::parse(&colors_key.string_or_empty("Custom"))
        .iter()
        .filter_map(|h| u32::from_str_radix(h.trim(), 16).ok().map(Color::from_bgr_value))
        .collect();
    c.display.toolbar_text = match key("Toolbar").dword("Text") {
        Some(0) => ToolbarText::None,
        Some(2) => ToolbarText::Bottom,
        _ => ToolbarText::Right,
    };

    // monitor: Monitor (bit mask, see above); \UI\Destination, Port, MyCall (REG_SZ)
    let mut m = r
        .string("Monitor")
        .and_then(|s| s.trim().parse::<i64>().ok())
        .map_or(MONITOR_DEFAULT, |v| v as u32);
    if m == 1 {
        m = MONITOR_DEFAULT;
    }
    let mon = &mut c.monitor;
    mon.status = m & MONITOR_STATUS != 0;
    mon.information = m & MONITOR_INFORMATION != 0;
    mon.information_content = m & MONITOR_INFORMATION_CONTENT != 0;
    mon.unproto = m & MONITOR_UNPROTO != 0;
    mon.local = m & MONITOR_LOCAL != 0;
    mon.information_binary = m & MONITOR_INFORMATION_BINARY != 0;
    mon.port = m & MONITOR_PORT != 0;
    let ui = key("UI");
    c.monitor.ui_destination = ui.string_or_empty("Destination");
    c.monitor.ui_port = ui.string_or_empty("Port");
    c.monitor.ui_my_call = ui.string_or_empty("MyCall");

    // files: \Folders\Receive (before 3.0 "Empfang"), Remote (REG_SZ)
    let folders = key("Folders");
    c.files.receive = folders.string_or_empty("Receive");
    c.files.remote = folders.string_or_empty("Remote");

    // extended: HighColor, \PGP\…, \SID\… (REG_SZ "1"/"0" and strings)
    c.extended.high_color = r.string_bool("HighColor", true);
    let pgp = key("PGP");
    c.extended.pgp = Pgp {
        collect_public_keys: pgp.string_bool("CollectPublicKeys", false),
        detailed_output: pgp.string_bool("DetailedOutput", false),
        comment: pgp.string_or_empty("Comment"),
        key: pgp.string_or_empty("Key"),
    };
    let sid = key("SID");
    c.extended.sid = Sid {
        send: sid.string_bool("SendSID", true),
        hide_sent: sid.string_bool("HideSentSID", true),
        hide_received: sid.string_bool("HideReceivedSID", true),
    };

    // own callsigns: \MyCalls\<call>\SSIDs (REG_DWORD, bit n for SSID n)
    c.my_calls = key("MyCalls")
        .subkeys
        .iter()
        .map(|(call, k)| my_call(call, k.dword("SSIDs").unwrap_or(0)))
        .collect();

    // texts: \Texts\"00".."13"\Text (REG_SZ, lines ending in CR) in the order of
    // Texts::get; an existing key gives its value (also ""). A missing one leaves the text
    // unset: Paxon showed its greeting and end in the language of the program then
    for id in 0..Texts::COUNT {
        if let Some(k) = r.key(&format!("Texts\\{id:02}")) {
            c.texts.set(id, Some(migrate::lines_from_cr(&k.string_or_empty("Text"))));
        }
    }

    // remote commands: \Remotes\<name> (REG_DWORD 0/1)
    for (name, value) in &key("Remotes").values {
        if let crate::reg::RegValue::Dword(d) = value {
            c.remote_commands.insert(name.to_lowercase(), *d != 0);
        }
    }

    // sounds: \Sounds\<event number, "00".."19">\Signal, Announcement (REG_DWORD ordinals
    // 0..3), SignalWavFile (REG_SZ). Paxon sets up its defaults only when there is no Sounds
    // key at all
    if let Some(sounds) = r.key("Sounds") {
        c.sounds.clear();
        for (id, name) in SOUND_EVENTS {
            let Some(k) = sounds.key(&format!("{id:02}")) else {
                continue;
            };
            let signal = match k.dword("Signal") {
                Some(1) => Signal::Silence,
                Some(2) => Signal::PcSpeaker,
                Some(3) => Signal::Wave,
                _ => Signal::Undefined,
            };
            let announcement = match k.dword("Announcement") {
                Some(1) => Announcement::Silence,
                Some(2) => Announcement::Voice,
                Some(3) => Announcement::Cw,
                _ => Announcement::Undefined,
            };
            c.sounds.insert(
                name.to_string(),
                Sound { signal, wav_file: k.string_or_empty("SignalWavFile"), announcement },
            );
        }
    }

    // devices: \Devices\<n>. Paxon took them in the order the registry lists its subkeys
    // (TRegistry.GetKeyNames), which is by name, not by number: 0, 1, 10, 11, 2, ...; that is
    // the order its users saw. At most 32 devices, as in Paxon.
    let mut devs: Vec<&(String, RegKey)> = key("Devices").subkeys.iter().collect();
    devs.sort_by(|a, b| registry_order(&a.0, &b.0));
    c.devices = devs.into_iter().filter_map(|(_, k)| device(k)).take(MAX_DEVICES).collect();

    // window positions: \Windows\Main\X, Y, DX, DY, S (window state 0..2), InputHeight,
    // MonitorHeight; \Windows\DeviceStatus\X, Y (REG_DWORD)
    let main = key("Windows\\Main");
    c.windows.main = MainWindow {
        x: main.int("X"),
        y: main.int("Y"),
        dpi: None,
        width: main.int("DX"),
        height: main.int("DY"),
        state: match main.dword("S") {
            Some(1) => WindowState::Minimized,
            Some(2) => WindowState::Maximized,
            _ => WindowState::Normal,
        },
        input_height: main.int("InputHeight").unwrap_or(64),
        monitor_height: main.int("MonitorHeight").unwrap_or(64),
    };
    let ds = key("Windows\\DeviceStatus");
    c.windows.device_status = Position { x: ds.int("X"), y: ds.int("Y"), dpi: None };

    // history: \History\OwnCallsign (comma list; before 3.0 "Eigenes Rufzeichen"), Station and
    // UI-Destination (comma list: call, "#port" …), SendTextBefore, SendTextAfter (REG_SZ; before
    // 3.0 "Senden Text Vorher"/"Nachher"), taken as they are
    let h = key("History");
    c.history = History {
        own_callsigns: comma_text::parse(&h.string_or_empty("OwnCallsign")),
        stations: stations(&h.string_or_empty("Station")),
        ui_destinations: stations(&h.string_or_empty("UI-Destination")),
        send_text_before: h.string_or_empty("SendTextBefore"),
        send_text_after: h.string_or_empty("SendTextAfter"),
    };

    // templates: \Templates\SendTextBefore and SendTextAfter (before 3.0 \Vorlagen\…): values
    // "00", "01" … with the templates, the default value with the template version. Without
    // the key there are none yet: the program adds its built-in ones, in its language
    if let Some(k) = r.key("Templates\\SendTextBefore") {
        c.templates.send_text_before = templates(k);
    }
    if let Some(k) = r.key("Templates\\SendTextAfter") {
        c.templates.send_text_after = templates(k);
    }

    // state: Dirty, ForceDatabaseCheck (REG_SZ "1"/"0"), LastVersion (REG_SZ)
    c.state = State {
        dirty: r.string_bool("Dirty", false),
        force_database_check: r.string_bool("ForceDatabaseCheck", false),
        last_version: r.string_or_empty("LastVersion"),
        update_offered: String::new(),
    };

    c.normalize();
    c
}

/// Before 3.0 some keys and values had German names. Runs only if
/// Paxon 3.x has not done it already (marker GermanNamesImported).
fn import_german_names(r: &mut RegKey) {
    if r.has_value("GermanNamesImported") {
        return;
    }
    const KEYS: [(&str, &str); 9] = [
        ("Geraete", "Devices"),
        ("Windows\\GeraeteStatus", "Windows\\DeviceStatus"),
        ("Klaenge", "Sounds"),
        ("Ordner", "Folders"),
        ("Texte", "Texts"),
        ("Verlauf", "History"),
        ("Vorlagen\\Senden Text Vorher", "Templates\\SendTextBefore"),
        ("Vorlagen\\Senden Text Nachher", "Templates\\SendTextAfter"),
        ("Eigene Rufzeichen", "MyCalls"),
    ];
    r.copy_value("Sprache", "Language", false);
    for (old, new) in KEYS {
        if let Some(src) = r.key(old).cloned() {
            r.key_mut(new).merge_missing(&src);
        }
    }
    if r.key("History").is_some() {
        let h = r.key_mut("History");
        h.copy_value("Eigenes Rufzeichen", "OwnCallsign", true);
        h.copy_value("Senden Text Vorher", "SendTextBefore", true);
        h.copy_value("Senden Text Nachher", "SendTextAfter", true);
    }
    if r.key("Folders").is_some() {
        r.key_mut("Folders").copy_value("Empfang", "Receive", true);
    }
    if r.key("Devices").is_some() {
        for (_, d) in &mut r.key_mut("Devices").subkeys {
            d.copy_value("Anschluss", "ComPort", true);
        }
    }
}

/// The font size in percent, with the bitmap font names before 3.8.
fn font_percent(r: &RegKey) -> u32 {
    let mut p = r.string("FontPercent").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
    if p == 0 {
        p = match r.string("Font") {
            Some("07x09" | "08x09") => 75,
            Some("08x13" | "08x15") => 125,
            Some("10x18") => 150,
            _ => 100,
        };
    }
    if CONSOLE_FONT_PERCENTS.contains(&p) { p } else { 100 }
}

/// Station history: call, "#port", call, "#port" …
fn stations(text: &str) -> Vec<MruStation> {
    let items = comma_text::parse(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let call = &items[i];
        if !call.is_empty() && !call.starts_with('#') {
            let mut port = String::new();
            if let Some(p) = items.get(i + 1).and_then(|n| n.strip_prefix('#')) {
                port = p.to_string();
                i += 1;
            }
            out.push(MruStation { call: call.clone(), port });
        }
        i += 1;
    }
    out
}

/// The most devices Paxon loads.
const MAX_DEVICES: usize = 32;

/// The order in which the registry lists subkeys: by name, ignoring case (each character in
/// upper case, compared as UTF-16), so "10" comes before "2".
pub(crate) fn registry_order(a: &str, b: &str) -> std::cmp::Ordering {
    fn upper(s: &str) -> Vec<u16> {
        let one = |c: char| {
            let mut u = c.to_uppercase();
            match (u.next(), u.next()) {
                (Some(u), None) => u,
                _ => c,
            }
        };
        s.chars().map(one).collect::<String>().encode_utf16().collect()
    }
    upper(a).cmp(&upper(b)).then_with(|| a.cmp(b))
}

fn templates(k: &RegKey) -> TemplateList {
    let mut items: Vec<(&String, &str)> = k
        .values
        .iter()
        .filter(|(n, _)| !n.is_empty())
        .filter_map(|(n, _)| k.string(n).filter(|s| !s.is_empty()).map(|s| (n, s)))
        .collect();
    // "00" … "99", "100": in the order Delphi wrote them (Format('%2.2d'))
    items.sort_by_key(|(n, _)| (n.len(), *n));
    TemplateList {
        version: k.string_or_empty(""),
        items: items.into_iter().map(|(_, s)| s.to_string()).collect(),
    }
}

/// An own callsign from its SSID bit mask; no bit set gives SSID 0.
fn my_call(call: &str, mask: u32) -> MyCall {
    let mut ssids: Vec<u8> = (0..16).filter(|i| mask & 1 << i != 0).collect();
    if ssids.is_empty() {
        ssids.push(0);
    }
    MyCall { call: call.to_uppercase(), ssids }
}

/// A device key: the default value names the device class (TKissDevice, TSixpackDevice,
/// TAxudpDevice, TFlexnetDevice, THostmodeSerialDevice; before 3.0 "1"/"2" or TGeraet…);
/// None for classes Paxon no longer knows (AGWPE, TFWin), which it drops. Subkeys named by a
/// number are the connections kept over a restart.
fn device(k: &RegKey) -> Option<Device> {
    let class = k.string_or_empty("");
    let class = class.to_ascii_lowercase();
    let kind = match class.as_str() {
        "tkissdevice" => DeviceKind::Kiss(tnc(k)),
        "tsixpackdevice" => DeviceKind::Sixpack(tnc(k)),
        "taxudpdevice" => DeviceKind::Axudp(axudp(k)),
        "tflexnetdevice" | "1" | "tgeraetflexnet" => DeviceKind::Flexnet,
        "thostmodeserialdevice" | "2" | "tgeraethostmode" | "tgeraethostmodeserial" => {
            DeviceKind::HostmodeSerial(hostmode(k))
        }
        _ => return None,
    };
    let saved_connections = k
        .subkeys
        .iter()
        .filter_map(|(name, s)| name.parse::<u32>().ok().map(|h| saved_connection(h, s)))
        .collect();
    Some(Device { kind, saved_connections })
}

/// KISS and 6PACK: Port, Parameters (REG_SZ, lines ending in CR LF); Baudrate, TxDelay,
/// Persistence, SlotTime, TxTail, KissPort (REG_DWORD); RtsCts, FullDuplex, SendParams
/// (REG_DWORD 0/1).
fn tnc(k: &RegKey) -> TncSettings {
    let d = TncSettings::default();
    TncSettings {
        port: k.string("Port").map_or(d.port, str::to_string),
        baudrate: k.int("Baudrate").map_or(d.baudrate, |v| v.clamp(50, 4_000_000) as u32),
        rts_cts: k.bool("RtsCts").unwrap_or(d.rts_cts),
        tx_delay: k.int("TxDelay").map_or(d.tx_delay, |v| v.clamp(0, 255) as u32),
        persistence: k.int("Persistence").map_or(d.persistence, |v| v.clamp(0, 255) as u32),
        slot_time: k.int("SlotTime").map_or(d.slot_time, |v| v.clamp(0, 255) as u32),
        tx_tail: k.int("TxTail").map_or(d.tx_tail, |v| v.clamp(0, 255) as u32),
        full_duplex: k.bool("FullDuplex").unwrap_or(d.full_duplex),
        kiss_port: k.int("KissPort").map_or(d.kiss_port, |v| v.clamp(0, 15) as u32),
        send_params: k.bool("SendParams").unwrap_or(d.send_params),
        parameters: k.string("Parameters").map_or(d.parameters, parameter_lines),
    }
}

/// The AX.25 parameters with LF line ends.
fn parameter_lines(s: &str) -> String {
    s.replace("\r\n", "\n")
}

/// AX.25 over UDP: Host, Parameters (REG_SZ); RemotePort, LocalPort, Keepalive (REG_DWORD).
fn axudp(k: &RegKey) -> AxudpSettings {
    let d = AxudpSettings::default();
    let port = |name: &str, default: u32| {
        k.int(name).map_or(default, |v| if (1..=65535).contains(&v) { v as u32 } else { default })
    };
    AxudpSettings {
        host: k.string("Host").map_or(d.host, str::to_string),
        remote_port: port("RemotePort", d.remote_port),
        local_port: port("LocalPort", d.local_port),
        keepalive: k
            .int("Keepalive")
            .map_or(d.keepalive, |v| v.clamp(0, AXUDP_MAX_KEEPALIVE as i32) as u32),
        parameters: k.string("Parameters").map_or(d.parameters, parameter_lines),
    }
}

/// Hostmode TNC: ComPort (REG_DWORD, number of the COM port; before 3.0 "Anschluss"), Baudrate
/// (REG_DWORD), Init and Deinit (REG_BINARY, NUL-terminated ANSI lines).
fn hostmode(k: &RegKey) -> HostmodeSerialSettings {
    let d = HostmodeSerialSettings::default();
    HostmodeSerialSettings {
        port: k.dword("ComPort").map_or(d.port, |n| format!("COM{n}")),
        baudrate: k.dword("Baudrate").unwrap_or(d.baudrate),
        init: nul_lines(k.binary("Init")),
        deinit: nul_lines(k.binary("Deinit")),
    }
}

/// NUL-terminated ANSI lines of Init and Deinit; a rest without NUL is dropped, as in Paxon.
fn nul_lines(data: Option<&[u8]>) -> Vec<String> {
    let Some(data) = data else { return Vec::new() };
    let mut lines = Vec::new();
    let mut rest = data;
    while let Some(n) = rest.iter().position(|&b| b == 0) {
        let line = &rest[..n.min(256)];
        lines.push(encoding_rs::WINDOWS_1252.decode_without_bom_handling(line).0.into_owned());
        rest = &rest[n + 1..];
    }
    lines
}

/// A connection kept over a restart, key named by the handle: C path,
/// R real path, M own call (REG_SZ); A outgoing (REG_DWORD 0/1); H connect history
/// (comma list); K channel (REG_DWORD, -1 none); T station type, BinMode protocol
/// (REG_DWORD ordinals); LocalEcho (REG_DWORD 0/1); L2 AX.25 link state (comma list).
/// S, the connection status, is not taken: a restored connection is always connected.
fn saved_connection(handle: u32, k: &RegKey) -> SavedConnection {
    SavedConnection {
        handle,
        path: k.string_or_empty("C"),
        real_path: k.string_or_empty("R"),
        my_call: k.string_or_empty("M"),
        outgoing: k.bool("A").unwrap_or(false),
        history: comma_text::parse(&k.string_or_empty("H")),
        channel: k.int("K").and_then(|n| u32::try_from(n).ok()),
        station_type: k
            .int("T")
            .map_or(StationType::Unknown, |n| migrate::station_type_of_number(n.into())),
        binary_protocol: k
            .int("BinMode")
            .and_then(|n| migrate::binary_protocol_of_number(n.into())),
        local_echo: k.dword("LocalEcho") != Some(0),
        link_state: comma_text::parse(&k.string_or_empty("L2")),
    }
}
