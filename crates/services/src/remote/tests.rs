use std::collections::BTreeMap;

use super::fs::mem::MemFs;
use super::*;

/// The German wording of the program (`[remote]` of the texts), for the answers below.
fn german(s: &Say) -> String {
    let help = |c: Command| match c {
        Command::Binmode => "Wählt ein Binärübertragungsprotokoll aus",
        Command::Echo => "Sendet Text zurück",
        _ => "…",
    };
    match s {
        Say::Help(c) => help(*c).into(),
        Say::HelpEnabled => "Verfügbare Fernsteuerbefehle:".into(),
        Say::HelpDisabled => "Gesperrte Fernsteuerbefehle:".into(),
        Say::InvalidCommand => "Ungültiger Fernsteuerbefehl.".into(),
        Say::Denied => "Fernsteuerbefehl gesperrt.".into(),
        Say::TooMany => "Zu viele Fernsteuerbefehle.".into(),
        Say::Version(v) => format!("Version {v}"),
        Say::Rang(true) => "Es hat geklingelt.".into(),
        Say::Rang(false) => "Es hat nicht geklingelt.".into(),
        Say::NoInfo => "Kein Info-Text vorhanden.".into(),
        Say::NoNews => "Keine Neuigkeiten.".into(),
        Say::SysOk => "Sysop-Anmeldung erfolgreich.".into(),
        Say::SysFailed => "Sysop-Anmeldung fehlgeschlagen.".into(),
        Say::SysNoPassword(c) => format!("Kein Sysop-Passwort (MD5) für {c} gespeichert."),
        Say::Error => "Fehler bei der Ausführung des Fernsteuerbefehls.".into(),
        Say::LoginRequired => "Erst mit //sys anmelden.".into(),
        Say::DirHeader { folder, wildcard } => format!("Inhalt von {folder}\\{wildcard}"),
        Say::DirSummary { files, bytes } => {
            format!("{files} Dateien, {} Bytes", thousands(&locale::Locale::fixed(), *bytes))
        }
        Say::DirDenied(p) | Say::ReadDenied(p) => format!("Zugriff verweigert. Ordner: {p}"),
        Say::CdCurrent(p) => format!("Aktueller Ordner: {p}"),
        Say::CdInvalid => "Ungültiger Parameter".into(),
        Say::DeleteNoParam => "Parameter erforderlich".into(),
        Say::DeleteNotFound => "Datei(en) nicht gefunden".into(),
        Say::Deleted(f) => format!("{f}: gelöscht"),
        Say::DeleteDenied(f) => format!("{f}: Zugriff verweigert"),
        Say::NameHello(n) => format!("Hallo {n}."),
        Say::NameUnknown => "Name unbekannt.".into(),
        Say::NameError | Say::RttError => "Fehler.".into(),
        Say::MheardTitle => "Zuletzt gehört:".into(),
        Say::MheardNone => "Noch keine Station gehört.".into(),
        Say::CStatusTitle => "Verbindungs-Status:".into(),
        Say::Rtt(s) => format!("Laufzeit: {s:.1} sek."),
        Say::Uptime(t) => format!("In Betrieb seit {t}."),
        Say::Activity(Some(t)) => format!("Letzte Eingabe vor {t}."),
        Say::Activity(None) => "Noch keine Eingabe seit dem Start.".into(),
    }
}

fn with_random(random: RandomSource) -> RemoteCommands {
    RemoteCommands::with_random(random, german)
}

#[derive(Default)]
struct Entry {
    name: String,
    commands: BTreeMap<String, bool>,
    sysop: BTreeMap<String, String>,
}

#[derive(Default)]
struct Db {
    entries: BTreeMap<String, Entry>,
}

impl Db {
    fn entry(&mut self, call: &str) -> &mut Entry {
        self.entries.entry(call.to_string()).or_default()
    }
}

impl Stations for Db {
    fn exists(&self, call: &str) -> bool {
        self.entries.contains_key(call)
    }
    fn remote_command(&self, call: &str, command: &str) -> Option<bool> {
        self.entries.get(call)?.commands.get(&command.to_uppercase()).copied()
    }
    fn name(&self, call: &str) -> String {
        self.entries.get(call).map(|e| e.name.clone()).unwrap_or_default()
    }
    fn set_name(&mut self, call: &str, name: &str) {
        self.entry(call).name = name.to_string();
    }
    fn add(&mut self, call: &str) -> bool {
        if self.exists(call) {
            return false;
        }
        self.entry(call);
        true
    }
    fn sysop_password(&self, call: &str, my_call: &str) -> String {
        self.entries.get(call).and_then(|e| e.sysop.get(my_call).cloned()).unwrap_or_default()
    }
}

struct Ctx {
    call: String,
    my_call: String,
    outgoing: bool,
    queued_blocks: usize,
    queued_files: Option<usize>,
    bin_mode: Option<BinaryProtocol>,
    settings: RemoteCommandSettings,
    db: Db,
    fs: MemFs,
    info: String,
    rang: bool,
    tick: u32,
    heard: Vec<HeardLine>,
    uptime: Duration,
    idle: Option<Duration>,
    /// None: the trait's default.
    locale: Option<locale::Locale>,
}

impl Ctx {
    fn new(call: &str) -> Self {
        Self {
            call: call.to_string(),
            my_call: "DL0PAX-2".to_string(),
            outgoing: false,
            queued_blocks: 0,
            queued_files: Some(0),
            bin_mode: Some(BinaryProtocol::AutoBin),
            settings: RemoteCommandSettings::default(),
            db: Db::default(),
            fs: MemFs::default(),
            info: String::new(),
            rang: false,
            tick: 100_000,
            heard: Vec::new(),
            uptime: Duration::ZERO,
            idle: None,
            locale: None,
        }
    }

    fn allow_all(&mut self) {
        for d in COMMANDS {
            self.settings.set_enabled(d.name, true);
        }
    }
}

impl RemoteContext for Ctx {
    fn call(&self) -> String {
        self.call.clone()
    }
    fn my_call(&self) -> String {
        self.my_call.clone()
    }
    fn outgoing(&self) -> bool {
        self.outgoing
    }
    fn queued_blocks(&self) -> usize {
        self.queued_blocks
    }
    fn queued_files(&self) -> Option<usize> {
        self.queued_files
    }
    fn bin_mode(&self) -> Option<BinaryProtocol> {
        self.bin_mode
    }
    fn tick_ms(&self) -> u32 {
        self.tick
    }
    fn version(&self) -> String {
        "3.7".to_string()
    }
    fn uptime(&self) -> Duration {
        self.uptime
    }
    fn idle(&self) -> Option<Duration> {
        self.idle
    }
    fn now(&self) -> (DateTime, DateTime) {
        let day = jiff::civil::date(2027, 1, 1);
        (day.at(0, 30, 5, 0), jiff::civil::date(2026, 12, 31).at(23, 30, 5, 0))
    }
    fn text(&mut self, kind: TextKind) -> String {
        if kind == TextKind::Info { self.info.clone() } else { String::new() }
    }
    fn connections(&self) -> Vec<ConnectionLine> {
        vec![ConnectionLine {
            my_call: "DL0PAX-2".into(),
            call: self.call.clone(),
            outgoing: false,
        }]
    }
    fn heard(&self, count: usize) -> Vec<HeardLine> {
        self.heard.iter().take(count).cloned().collect()
    }
    fn ring(&mut self) -> bool {
        self.rang = true;
        true
    }
    fn settings(&self) -> &RemoteCommandSettings {
        &self.settings
    }
    fn stations(&self) -> &dyn Stations {
        &self.db
    }
    fn stations_mut(&mut self) -> &mut dyn Stations {
        &mut self.db
    }
    fn remote_fs(&self) -> &dyn RemoteFs {
        &self.fs
    }
    fn remote_fs_mut(&mut self) -> &mut dyn RemoteFs {
        &mut self.fs
    }
    fn locale(&self) -> locale::Locale {
        self.locale.clone().unwrap_or_else(locale::Locale::fixed)
    }
}

/// Random source that returns the same bytes each time.
fn fixed(bytes: &'static [u8]) -> RandomSource {
    Box::new(move |buf: &mut [u8]| {
        for (i, b) in buf.iter_mut().enumerate() {
            *b = bytes[i % bytes.len()];
        }
        true
    })
}

fn texts(actions: &[Action]) -> String {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::Send { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn run(rc: &mut RemoteCommands, ctx: &mut Ctx, line: &str) -> String {
    texts(&rc.handle_line(line, ctx))
}

#[test]
fn finds_abbreviations() {
    assert_eq!(find("e"), Some(Command::Echo));
    assert_eq!(find("DEL"), Some(Command::Delete));
    assert_eq!(find("de"), None);
    assert_eq!(find("di"), None);
    assert_eq!(find("dir"), Some(Command::Dir));
    assert_eq!(find("disc"), Some(Command::Disconnect));
    assert_eq!(find("c"), None);
    assert_eq!(find("cd"), Some(Command::Cd));
    assert_eq!(find("cs"), Some(Command::CStatus));
    assert_eq!(find("r"), Some(Command::Read));
    assert_eq!(find("ri"), Some(Command::Ring));
    assert_eq!(find("echoo"), None);
    assert_eq!(find("sy"), None);
}

#[test]
fn command_list_marks_abbreviations() {
    let l = command_list();
    assert_eq!(
        l,
        [
            "ACtivity",
            "BINmode",
            "CD",
            "COMP",
            "CStatus",
            "DELete",
            "DIR",
            "DISconnect",
            "Echo",
            "Help",
            "Info",
            "MHeard",
            "Name",
            "NEws",
            "Quit",
            "Read",
            "RIng",
            "RTt",
            "SID",
            "SYS",
            "TIme",
            "UPtime",
            "Version"
        ]
    );
}

#[test]
fn line_detection() {
    assert!(is_remote_command("//help\r"));
    assert!(!is_remote_command("///x"));
    assert!(!is_remote_command("// x"));
    assert!(!is_remote_command("//"));
    assert!(!is_remote_command("hello"));
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    assert!(rc.handle_line("hello\r", &mut ctx).is_empty());
}

#[test]
fn echo_version_and_unknown() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    assert_eq!(run(&mut rc, &mut ctx, "//e  hello ^Z \r"), "hello ^Z\r");
    let a = rc.handle_line("//e x", &mut ctx);
    assert_eq!(a, vec![Action::Send { text: "x\r".into(), control_chars: false }]);
    assert_eq!(run(&mut rc, &mut ctx, "//V"), "<Paxon>: Version 3.7\r");
    let a = rc.handle_line("//xyz", &mut ctx);
    assert_eq!(
        a,
        vec![Action::Send {
            text: "<Paxon>: Ungültiger Fernsteuerbefehl.\r".into(),
            control_chars: true
        }]
    );
    assert_eq!(run(&mut rc, &mut ctx, "//dir"), "<Paxon>: Fernsteuerbefehl gesperrt.\r");
    assert_eq!(rc.handle_line("//q", &mut ctx), vec![Action::SendEndText, Action::Disconnect]);
}

/// Where we have connected, a message read in a mailbox gives it no command through `//echo`.
#[test]
fn echo_gives_a_mailbox_no_command() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DB0ABC");
    ctx.outgoing = true;
    assert_eq!(run(&mut rc, &mut ctx, "//e K 123"), "> K 123\r");
    assert_eq!(run(&mut rc, &mut ctx, "//echo /ex"), "> /ex\r");
    assert_eq!(run(&mut rc, &mut ctx, "//e //rtt 4711"), "//rtt 4711\r");
}

#[test]
fn full_queue_ignores_commands() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.queued_blocks = MAX_QUEUED_FOR_REMOTE + 1;
    assert_eq!(rc.handle_line("//help", &mut ctx), vec![Action::Ignored]);
}

#[test]
fn permissions_per_station() {
    let s = RemoteCommandSettings::default();
    let mut db = Db::default();
    // global default
    assert!(remote_command_allowed("DL1ABC", "echo", &s, &db));
    assert!(!remote_command_allowed("DL1ABC", "dir", &s, &db));
    // entry without SSID: grants only for SSID 0, denials for all SSIDs
    db.entry("DL1ABC").commands.insert("DIR".into(), true);
    db.entry("DL1ABC").commands.insert("ECHO".into(), false);
    assert!(remote_command_allowed("DL1ABC", "dir", &s, &db));
    assert!(remote_command_allowed("DL1ABC-0", "dir", &s, &db));
    assert!(!remote_command_allowed("DL1ABC-5", "dir", &s, &db));
    assert!(!remote_command_allowed("DL1ABC-5", "echo", &s, &db));
    // "CALL-0" before "CALL"
    db.entry("DL1ABC-0").commands.insert("DIR".into(), false);
    assert!(!remote_command_allowed("DL1ABC", "dir", &s, &db));
    // own entry of the SSID
    db.entry("DL1ABC-5").commands.insert("DIR".into(), true);
    db.entry("DL1ABC-5").commands.insert("ECHO".into(), true);
    assert!(remote_command_allowed("DL1ABC-5", "dir", &s, &db));
    assert!(remote_command_allowed("DL1ABC-5", "echo", &s, &db));
    // what "CALL-0" leaves open comes from "CALL"
    let mut db = Db::default();
    db.entry("DL1ABC-0").commands.insert("DIR".into(), true);
    db.entry("DL1ABC").commands.insert("READ".into(), true);
    for call in ["DL1ABC", "DL1ABC-0"] {
        assert!(remote_command_allowed(call, "dir", &s, &db));
        assert!(remote_command_allowed(call, "read", &s, &db));
    }
    // an entry of the SSID denies what is allowed otherwise; what it leaves open: only the
    // denials of the entry without SSID, else the global setting
    db.entry("DL1ABC-2").commands.insert("ECHO".into(), false);
    assert!(!remote_command_allowed("DL1ABC-2", "echo", &s, &db));
    assert!(!remote_command_allowed("DL1ABC-2", "read", &s, &db));
    assert!(remote_command_allowed("DL1ABC-2", "help", &s, &db));
    db.entry("DL1ABC").commands.insert("HELP".into(), false);
    assert!(!remote_command_allowed("DL1ABC-2", "help", &s, &db));
}

#[test]
fn help_lists_enabled_and_denied() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    let t = run(&mut rc, &mut ctx, "//h");
    assert!(t.starts_with("<Paxon>: Verfügbare Fernsteuerbefehle:\r\r  //BINmode    - Wählt"));
    assert!(t.contains("  //Echo       - Sendet Text zurück\r"));
    assert!(
        t.ends_with("Gesperrte Fernsteuerbefehle: ACtivity, CD, CStatus, DELete, DIR, Read.\r\r")
    );
}

#[test]
fn sys_login_with_fixed_random() {
    let mut rc = with_random(fixed(&[3, 14, 15, 92, 65, 35, 89, 79, 32, 38]));
    let mut ctx = Ctx::new("DL1ABC-3");
    ctx.allow_all();
    ctx.fs.add("a.txt", false, 1);
    // without password
    assert_eq!(
        run(&mut rc, &mut ctx, "//sys"),
        "<Paxon>: Kein Sysop-Passwort (MD5) für DL1ABC-3 gespeichert.\r"
    );
    // the entry without SSID counts (`try_without_ssid`), the password for the own call without SSID
    ctx.db.entry("DL1ABC").sysop.insert("DL0PAX".into(), "geheim\r\n".into());
    assert_eq!(run(&mut rc, &mut ctx, "//del a.txt"), "<Paxon>: Erst mit //sys anmelden.\r");
    assert_eq!(run(&mut rc, &mut ctx, "//sys"), "DL0PAX> [3452559928]\r");
    let answer = md5_hex("3452559928geheim");
    // other lines in between do not count as answer and go on
    assert!(rc.handle_line("some text", &mut ctx).is_empty());
    assert_eq!(
        run(&mut rc, &mut ctx, &(answer.to_uppercase() + "\r")),
        "<Paxon>: Sysop-Anmeldung erfolgreich.\r"
    );
    assert!(rc.sysop_logged_in());
    assert_eq!(run(&mut rc, &mut ctx, "//del a.txt"), "<Paxon>: a.txt: gelöscht\r");
    // a new //sys logs out; a wrong answer fails and is consumed
    run(&mut rc, &mut ctx, "//sys");
    assert!(!rc.sysop_logged_in());
    assert_eq!(
        run(&mut rc, &mut ctx, &"0".repeat(32)),
        "<Paxon>: Sysop-Anmeldung fehlgeschlagen.\r"
    );
    assert!(!rc.sysop_logged_in());
    // only one answer per challenge: a second one is just a line
    assert!(rc.handle_line(&answer, &mut ctx).is_empty());
}

#[test]
fn sys_challenge_expires_after_five_lines() {
    let mut rc = with_random(fixed(&[0]));
    let mut ctx = Ctx::new("DL1ABC");
    ctx.db.entry("DL1ABC-0").sysop.insert("DL0PAX".into(), "pw".into());
    assert_eq!(run(&mut rc, &mut ctx, "//sys"), "DL0PAX> [0000000000]\r");
    for _ in 0..LOGIN_ANSWER_LINES {
        assert!(rc.handle_line("x", &mut ctx).is_empty());
    }
    assert!(rc.handle_line(&md5_hex("0000000000pw"), &mut ctx).is_empty());
    assert!(!rc.sysop_logged_in());
}

#[test]
fn random_digits_are_unbiased_and_need_a_source() {
    // bytes 250..255 are dropped
    let mut rc = with_random(fixed(&[255, 251, 7, 250, 19]));
    let mut ctx = Ctx::new("DL1ABC");
    ctx.db.entry("DL1ABC-0").sysop.insert("DL0PAX".into(), "pw".into());
    assert_eq!(run(&mut rc, &mut ctx, "//sys"), "DL0PAX> [7979797979]\r");
    let mut rc = with_random(Box::new(|_: &mut [u8]| false));
    assert_eq!(
        run(&mut rc, &mut ctx, "//sys"),
        "<Paxon>: Fehler bei der Ausführung des Fernsteuerbefehls.\r"
    );
    assert!(rc.check_login(&md5_hex("pw")).is_none());
}

#[test]
fn md5_of_ansi_text() {
    assert_eq!(md5_hex(""), "d41d8cd98f00b204e9800998ecf8427e");
    // Windows-1252 bytes: "ä" is the byte E4
    assert_eq!(md5_hex("ä"), "c15bcc5577f9fade4b4a3256190a59b0");
}

fn mem_fs(ctx: &mut Ctx) {
    ctx.fs.add("readme.txt", false, 1234567);
    ctx.fs.add("b.bin", false, 10);
    ctx.fs.add("sub", true, 0);
    ctx.fs.add("sub/x.txt", false, 5);
    ctx.fs.add("sub/deeper", true, 0);
    ctx.fs.add_link("jump");
    ctx.fs.add("jump/secret.txt", false, 7);
}

#[test]
fn dir_listing() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    mem_fs(&mut ctx);
    let t = run(&mut rc, &mut ctx, "//dir");
    assert_eq!(
        t,
        "<Paxon>: Inhalt von \\*\r\r\
         07.12.2026 14:05          10 b.bin\r\
         07.12.2026 14:05   1.234.567 readme.txt\r\
         07.12.2026 14:05 <DIR>       sub\\\r\
         \r         2 Dateien, 1.234.577 Bytes\r"
    );
    let t = run(&mut rc, &mut ctx, "//dir sub/*.txt");
    assert!(t.starts_with("<Paxon>: Inhalt von sub\\*.txt\r\r"));
    assert!(t.ends_with("1 Dateien, 5 Bytes\r"));
    assert_eq!(
        run(&mut rc, &mut ctx, "//dir ..\\.."),
        "<Paxon>: Zugriff verweigert. Ordner: ..\\..\r"
    );
    assert_eq!(run(&mut rc, &mut ctx, "//dir jump"), "<Paxon>: Zugriff verweigert. Ordner: jump\r");
    assert_eq!(
        run(&mut rc, &mut ctx, "//dir C:\\Windows"),
        "<Paxon>: Zugriff verweigert. Ordner: C:\\Windows\r"
    );
}

/// A folder of more than `MAX_FILE_COUNT` files lists the first 1000 by name, and the summary
/// counts those.
#[test]
fn dir_lists_at_most_a_thousand_files() {
    assert_eq!(fs::MAX_FILE_COUNT, 1000);
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    for i in 0..=1000 {
        ctx.fs.add(&format!("f{i:04}.txt"), false, 1);
    }
    let a = rc.call("//dir", &mut ctx);
    let lines: Vec<&str> = a
        .iter()
        .filter_map(|a| match a {
            Action::Send { text, .. } if text.ends_with(".txt\r") => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 1000);
    assert!(lines[0].ends_with(" f0000.txt\r"), "{}", lines[0]);
    assert!(lines[999].ends_with(" f0999.txt\r"), "{}", lines[999]);
    // header, the lines, an empty line and the summary
    assert_eq!(a.len(), 1003);
    assert_eq!(texts(&a[1002..]), "         1000 Dateien, 1.000 Bytes\r");
}

/// xorshift64*.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

/// Random command lines (known and unknown words, paths with "..", separators, wildcards,
/// characters of several bytes, control characters) never panic, and the working folder
/// stays inside the remote folder.
#[test]
fn random_command_lines_never_panic() {
    const WORDS: [&str; 30] = [
        "bin", "binmode", "cd", "cs", "cstatus", "del", "delete", "dir", "disc", "e", "echo", "h",
        "help", "i", "n", "name", "ne", "q", "r", "read", "ri", "rt", "rtt", "sid", "sys", "v",
        "DIR", "Cd", "xyz", "",
    ];
    const PIECES: [&str; 28] = [
        "..", ".", "\\", "/", "*", "?", "*.*", "sub", "deeper", "b.bin", "jump", "*.txt", " ",
        "  ", "ä", "€", "😀", "\r", "\0", "\x07", "C:", ":", "^Z", "-1", "97600", "1e9", "d", "a",
    ];
    let mut rng = Rng::new(7);
    let mut rc = with_random(fixed(&[1]));
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    ctx.db.entry("DL1ABC-0").sysop.insert("DL0PAX".into(), "pw".into());
    for n in 0..10_000 {
        if n % 100 == 0 {
            // a fresh folder, and logged in, so that //del has something to do
            ctx.fs = MemFs::default();
            mem_fs(&mut ctx);
            run(&mut rc, &mut ctx, "//sys");
            run(&mut rc, &mut ctx, &md5_hex("1111111111pw"));
        }
        ctx.tick = ctx.tick.wrapping_add(COMMAND_PERIOD);
        let mut line = rng.pick(&["//", "", "///", "// ", "/"]).to_string();
        line.push_str(rng.pick(&WORDS));
        for _ in 0..rng.below(8) {
            line.push_str(rng.pick(&PIECES));
        }
        if rng.below(2) == 0 {
            line.push('\r');
        }
        let actions = if rng.below(4) == 0 {
            rc.handle_line(&line, &mut ctx)
        } else {
            rc.call(&line, &mut ctx)
        };
        assert!(actions.len() <= 1003, "{line:?}");
        let wd = rc.working_dir();
        assert!(wd.split('\\').all(|p| p != ".." && p != "."), "{line:?}: {wd:?}");
    }
}

/// `//mheard`: the ten heard last with time and digipeaters.
#[test]
fn stations_heard() {
    let mut rc = with_random(fixed(&[0]));
    let mut ctx = Ctx::new("DL1ABC");
    assert_eq!(run(&mut rc, &mut ctx, "//mh"), "<Paxon>: Noch keine Station gehört.\r");
    let at = jiff::civil::date(2026, 12, 23).at(18, 5, 9, 0);
    ctx.heard =
        (0..12).map(|n| HeardLine { call: format!("DL{n}XYZ-7"), at, via: Vec::new() }).collect();
    ctx.heard[1].via = vec!["DB0XY".into(), "DB0ABC".into()];
    let text = run(&mut rc, &mut ctx, "//mheard");
    let lines: Vec<&str> = text.split('\r').collect();
    assert_eq!(lines[0], "<Paxon>: Zuletzt gehört:");
    assert_eq!(lines[2], "  DL0XYZ-7   23.12.2026 18:05");
    assert_eq!(lines[3], "  DL1XYZ-7   23.12.2026 18:05  via DB0XY DB0ABC");
    assert_eq!(lines[2..].iter().filter(|l| !l.is_empty()).count(), 10);
    // more text behind it: no command
    assert_eq!(rc.handle_line("//mheard - stations heard", &mut ctx), vec![]);
}

/// `//time`, `//uptime` and `//activity`, the last one only once it is allowed.
#[test]
fn time_uptime_and_activity() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    assert_eq!(
        run(&mut rc, &mut ctx, "//ti"),
        "<Paxon>: 01.01.2027 00:30:05 (UTC: 31.12.2026 23:30:05)\r"
    );
    for (secs, text) in [
        (0, "0 s"),
        (59, "59 s"),
        (60, "1 min"),
        (3_599, "59 min"),
        (3_600, "1 h 0 min"),
        (86_399, "23 h 59 min"),
        (60 * 86_400 + 3 * 3_600 + 5 * 60 + 7, "60 d 3 h 5 min"),
    ] {
        ctx.uptime = Duration::from_secs(secs);
        let answer = run(&mut rc, &mut ctx, "//uptime");
        assert_eq!(answer, format!("<Paxon>: In Betrieb seit {text}.\r"));
    }
    assert_eq!(run(&mut rc, &mut ctx, "//activity"), "<Paxon>: Fernsteuerbefehl gesperrt.\r");
    ctx.settings.set_enabled("activity", true);
    let answer = run(&mut rc, &mut ctx, "//ac");
    assert_eq!(answer, "<Paxon>: Noch keine Eingabe seit dem Start.\r");
    ctx.idle = Some(Duration::from_secs(300));
    assert_eq!(run(&mut rc, &mut ctx, "//activity"), "<Paxon>: Letzte Eingabe vor 5 min.\r");
}

/// The tick of the station's own `//rtt` comes back as it went out, or as the signed number
/// the Delphi version makes of it.
#[test]
fn rtt_after_long_running() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.tick = 2_200_000_000;
    assert_eq!(run(&mut rc, &mut ctx, "//rtt"), "//e //rtt 2200000000\r");
    ctx.tick += 3_000;
    assert_eq!(run(&mut rc, &mut ctx, "//rtt 2200000000"), "<Paxon>: Laufzeit: 3.0 sek.\r");
    assert_eq!(run(&mut rc, &mut ctx, "//rtt -2094967296"), "<Paxon>: Laufzeit: 3.0 sek.\r");
    // the tick has started again in between
    ctx.tick = 1_000;
    assert_eq!(run(&mut rc, &mut ctx, "//rtt 4294966296"), "<Paxon>: Laufzeit: 2.0 sek.\r");
    for p in ["0", "4294967296", "1e9", "-"] {
        assert_eq!(run(&mut rc, &mut ctx, &format!("//rtt {p}")), "<Paxon>: Fehler.\r", "{p}");
    }
}

/// Lines like commands in the help of another program: not carried out, not answered.
#[test]
fn a_command_without_parameters_stands_alone() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    for d in COMMANDS.iter().filter(|d| !d.command.takes_parameters()) {
        let line = format!("//{} - what it does\r", d.name);
        assert_eq!(rc.handle_line(&line, &mut ctx), Vec::new(), "{line}");
    }
    assert!(!ctx.rang);
    assert_eq!(rc.handle_line("//q", &mut ctx), vec![Action::SendEndText, Action::Disconnect]);
    assert_eq!(
        rc.handle_line("//quit \r", &mut ctx),
        vec![Action::SendEndText, Action::Disconnect]
    );
    assert_eq!(run(&mut rc, &mut ctx, "//e - a"), "- a\r");
}

#[test]
fn a_flood_of_commands_is_answered_once() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    // the tick starts again meanwhile
    ctx.tick = u32::MAX - 1_000;
    for n in 0..MAX_COMMANDS {
        ctx.tick = ctx.tick.wrapping_add(100);
        assert_eq!(run(&mut rc, &mut ctx, &format!("//e {n}")), format!("{n}\r"));
    }
    assert_eq!(run(&mut rc, &mut ctx, "//e x"), "<Paxon>: Zu viele Fernsteuerbefehle.\r");
    for _ in 0..5 {
        assert_eq!(rc.handle_line("//xyz", &mut ctx), vec![Action::Ignored]);
    }
    ctx.tick = ctx.tick.wrapping_add(COMMAND_PERIOD);
    assert_eq!(run(&mut rc, &mut ctx, "//e x"), "x\r");
    // the bell rings less often
    for n in 0..=MAX_RINGS {
        ctx.rang = false;
        run(&mut rc, &mut ctx, "//ring");
        assert_eq!(ctx.rang, n < MAX_RINGS);
    }
}

#[test]
fn dir_dates_in_the_regional_format() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    ctx.fs.add("b.bin", false, 10);
    let mut us = locale::Locale::fixed();
    us.short_date_format = "M/d/yyyy".into();
    us.short_time_format = "h:mm AMPM".into();
    us.date_separator = '/';
    us.time_pm = "PM".into();
    ctx.locale = Some(us);
    let t = run(&mut rc, &mut ctx, "//dir");
    assert!(t.contains("\r12/7/2026 2:05 PM          10 b.bin\r"), "{t:?}");
}

#[test]
fn cd_stays_inside() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    mem_fs(&mut ctx);
    assert_eq!(run(&mut rc, &mut ctx, "//cd"), "<Paxon>: Aktueller Ordner: \\\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd sub"), "<Paxon>: Aktueller Ordner: sub\\\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd de*"), "<Paxon>: Aktueller Ordner: sub\\deeper\\\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd ../../.."), "<Paxon>: Ungültiger Parameter\r");
    assert_eq!(rc.working_dir(), "sub\\deeper");
    assert_eq!(run(&mut rc, &mut ctx, "//cd /"), "<Paxon>: Aktueller Ordner: \\\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd \\sub\\"), "<Paxon>: Aktueller Ordner: sub\\\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd .."), "<Paxon>: Aktueller Ordner: \\\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd jump"), "<Paxon>: Ungültiger Parameter\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd j*"), "<Paxon>: Ungültiger Parameter\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd ..\\Windows"), "<Paxon>: Ungültiger Parameter\r");
    assert_eq!(run(&mut rc, &mut ctx, "//cd readme.txt"), "<Paxon>: Ungültiger Parameter\r");
    assert_eq!(rc.working_dir(), "");
}

#[test]
fn read_queues_files() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    mem_fs(&mut ctx);
    let a = rc.handle_line("//r readme.txt", &mut ctx);
    assert_eq!(
        a,
        vec![Action::SendFile {
            path: PathBuf::from("/remote/readme.txt"),
            name: "readme.txt".into(),
            folder: String::new(),
            protocol: BinaryProtocol::AutoBin
        }]
    );
    ctx.bin_mode = Some(BinaryProtocol::Didadit);
    let a = rc.handle_line("//r *", &mut ctx);
    assert_eq!(a.len(), 2);
    assert!(
        a.iter().all(|x| matches!(x, Action::SendFile { protocol: BinaryProtocol::Didadit, .. }))
    );
    // folders are not read as a whole, links and paths outside are refused
    assert_eq!(run(&mut rc, &mut ctx, "//r sub"), "<Paxon>: Zugriff verweigert. Ordner: sub\r");
    assert_eq!(
        run(&mut rc, &mut ctx, "//r jump/secret.txt"),
        "<Paxon>: Zugriff verweigert. Ordner: jump\\secret.txt\r"
    );
    assert_eq!(
        run(&mut rc, &mut ctx, "//r ../x.txt"),
        "<Paxon>: Zugriff verweigert. Ordner: ..\\x.txt\r"
    );
    assert_eq!(
        run(&mut rc, &mut ctx, "//r nothing.txt"),
        "<Paxon>: Zugriff verweigert. Ordner: \r"
    );
    // full file queue
    ctx.queued_files = Some(MAX_QUEUED_FILES - 1);
    let a = rc.handle_line("//r *", &mut ctx);
    assert!(matches!(a[0], Action::SendFile { .. }));
    assert_eq!(texts(&a[1..]), "<Paxon>: Zugriff verweigert. Ordner: *\r");
    ctx.queued_files = None;
    assert_eq!(run(&mut rc, &mut ctx, "//r b.bin"), "<Paxon>: Zugriff verweigert. Ordner: b.bin\r");
}

#[test]
fn delete_needs_login_and_explicit_names() {
    let mut rc = with_random(fixed(&[1]));
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    mem_fs(&mut ctx);
    ctx.db.entry("DL1ABC-0").sysop.insert("DL0PAX".into(), "pw".into());
    run(&mut rc, &mut ctx, "//sys");
    run(&mut rc, &mut ctx, &md5_hex("1111111111pw"));
    assert!(rc.sysop_logged_in());
    assert_eq!(run(&mut rc, &mut ctx, "//del"), "<Paxon>: Parameter erforderlich\r");
    assert_eq!(run(&mut rc, &mut ctx, "//del sub"), "<Paxon>: Datei(en) nicht gefunden\r");
    assert_eq!(run(&mut rc, &mut ctx, "//del ."), "<Paxon>: Datei(en) nicht gefunden\r");
    assert_eq!(
        run(&mut rc, &mut ctx, "//del ../readme.txt"),
        "<Paxon>: Datei(en) nicht gefunden\r"
    );
    assert_eq!(
        run(&mut rc, &mut ctx, "//del jump/secret.txt"),
        "<Paxon>: Datei(en) nicht gefunden\r"
    );
    assert!(ctx.fs.entries.contains_key("jump/secret.txt"));
    assert_eq!(run(&mut rc, &mut ctx, "//del sub/*.txt"), "<Paxon>: x.txt: gelöscht\r");
    assert!(!ctx.fs.entries.contains_key("sub/x.txt"));
    assert!(ctx.fs.entries.contains_key("sub/deeper"));
}

#[test]
fn name_rules() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    assert_eq!(run(&mut rc, &mut ctx, "//n"), "<Paxon>: Name unbekannt.\r");
    assert_eq!(run(&mut rc, &mut ctx, "//n  Ulf^Z\x07 "), "<Paxon>: Hallo UlfZ.\r");
    assert_eq!(ctx.db.name("DL1ABC"), "UlfZ");
    assert_eq!(run(&mut rc, &mut ctx, "//n"), "<Paxon>: Hallo UlfZ.\r");
    let long = "x".repeat(40);
    assert_eq!(
        run(&mut rc, &mut ctx, &format!("//n {long}")),
        format!("<Paxon>: Hallo {}.\r", &long[..30])
    );
    // another SSID may not overwrite the name of the entry without SSID, nor get an entry
    let mut ctx5 = Ctx::new("DL1ABC-5");
    ctx5.db = std::mem::take(&mut ctx.db);
    assert_eq!(run(&mut rc, &mut ctx5, "//n Mallory"), "<Paxon>: Fehler.\r");
    assert!(!ctx5.db.exists("DL1ABC-5"));
    // but fill in a missing name
    ctx5.db.set_name("DL1ABC", "");
    assert_eq!(run(&mut rc, &mut ctx5, "//n Ulf"), "<Paxon>: Hallo Ulf.\r");
    assert_eq!(ctx5.db.name("DL1ABC"), "Ulf");
    // it hears that name and may give it again
    assert_eq!(run(&mut rc, &mut ctx5, "//n"), "<Paxon>: Hallo Ulf.\r");
    assert_eq!(run(&mut rc, &mut ctx5, "//n Ulf"), "<Paxon>: Hallo Ulf.\r");
    // SSID 0 is the station without SSID
    let mut ctx0 = Ctx::new("DL1ABC-0");
    ctx0.db = std::mem::take(&mut ctx5.db);
    assert_eq!(run(&mut rc, &mut ctx0, "//n Ulrich"), "<Paxon>: Hallo Ulrich.\r");
    assert_eq!(ctx0.db.name("DL1ABC"), "Ulrich");
    assert!(!ctx0.db.exists("DL1ABC-0"));
    // a station not known yet gets its entry without SSID
    let mut ctx1 = Ctx::new("DL2XY-1");
    assert_eq!(run(&mut rc, &mut ctx1, "//n Eva"), "<Paxon>: Hallo Eva.\r");
    assert_eq!(ctx1.db.name("DL2XY"), "Eva");
    assert!(!ctx1.db.exists("DL2XY-1"));
}

#[test]
fn misc_commands() {
    let mut rc = RemoteCommands::new(german);
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    assert_eq!(run(&mut rc, &mut ctx, "//rt"), "//e //rtt 100000\r");
    assert_eq!(run(&mut rc, &mut ctx, "//rtt 97600"), "<Paxon>: Laufzeit: 2.4 sek.\r");
    assert_eq!(run(&mut rc, &mut ctx, "//rtt abc"), "<Paxon>: Fehler.\r");
    assert_eq!(run(&mut rc, &mut ctx, "//ri"), "<Paxon>: Es hat geklingelt.\r");
    assert!(ctx.rang);
    assert_eq!(run(&mut rc, &mut ctx, "//i"), "<Paxon>: Kein Info-Text vorhanden.\r");
    ctx.info = "Info ^D\r".into();
    assert_eq!(
        rc.handle_line("//i", &mut ctx),
        vec![Action::Send { text: "Info ^D\r".into(), control_chars: true }]
    );
    assert_eq!(run(&mut rc, &mut ctx, "//ne"), "<Paxon>: Keine Neuigkeiten.\r");
    assert_eq!(
        run(&mut rc, &mut ctx, "//cs"),
        "<Paxon>: Verbindungs-Status:\r\r  DL0PAX-2  < DL1ABC   \r\r"
    );
    assert_eq!(
        rc.handle_line("//bin d", &mut ctx),
        vec![Action::SetBinMode(BinaryProtocol::Didadit), prompt("Übertragungsprotokoll: DIDADIT")]
    );
    assert_eq!(run(&mut rc, &mut ctx, "//bin xyz"), "<Paxon>: Übertragungsprotokoll: AUTOBIN\r");
    assert_eq!(rc.handle_line("//sid", &mut ctx), vec![Action::SendSid]);
    assert_eq!(rc.handle_line("//disc", &mut ctx), vec![Action::Disconnect]);
}

/// TR-5: after three wrong answers the connection gets no further challenge.
#[test]
fn sys_is_locked_after_three_failures() {
    let mut rc = with_random(fixed(&[1]));
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    ctx.db.entry("DL1ABC-0").sysop.insert("DL0PAX".into(), "pw".into());
    for _ in 0..MAX_FAILED_LOGINS {
        assert_eq!(run(&mut rc, &mut ctx, "//sys"), "DL0PAX> [1111111111]\r");
        assert_eq!(
            run(&mut rc, &mut ctx, &"0".repeat(32)),
            "<Paxon>: Sysop-Anmeldung fehlgeschlagen.\r"
        );
    }
    assert_eq!(run(&mut rc, &mut ctx, "//sys"), "<Paxon>: Fernsteuerbefehl gesperrt.\r");
    // the right answer is no answer any more
    assert!(rc.handle_line(&md5_hex("1111111111pw"), &mut ctx).is_empty());
    assert!(!rc.sysop_logged_in());

    // a challenge that ran out without an answer is no failure, a success clears the count
    let mut rc = with_random(fixed(&[1]));
    for _ in 0..2 {
        run(&mut rc, &mut ctx, "//sys");
        run(&mut rc, &mut ctx, &"0".repeat(32));
    }
    run(&mut rc, &mut ctx, "//sys");
    run(&mut rc, &mut ctx, &md5_hex("1111111111pw"));
    assert!(rc.sysop_logged_in());
    for _ in 0..2 {
        run(&mut rc, &mut ctx, "//sys");
        run(&mut rc, &mut ctx, &"0".repeat(32));
    }
    assert_eq!(run(&mut rc, &mut ctx, "//sys"), "DL0PAX> [1111111111]\r");
}

/// TR-5: the login belongs to the station that answered the challenge.
#[test]
fn sys_login_is_bound_to_the_call() {
    let mut rc = with_random(fixed(&[1]));
    let mut ctx = Ctx::new("DL1ABC");
    ctx.allow_all();
    mem_fs(&mut ctx);
    ctx.db.entry("DL1ABC-0").sysop.insert("DL0PAX".into(), "pw".into());
    run(&mut rc, &mut ctx, "//sys");
    run(&mut rc, &mut ctx, &md5_hex("1111111111pw"));
    assert!(rc.sysop_logged_in());
    // the connection goes on to another station ("*** reconnected to")
    ctx.call = "DL9ZZZ".into();
    assert_eq!(run(&mut rc, &mut ctx, "//del sub/*.txt"), "<Paxon>: Erst mit //sys anmelden.\r");
    assert!(ctx.fs.entries.contains_key("sub/x.txt"));
    assert!(!rc.sysop_logged_in());
    // and stays lost when the first call comes back
    ctx.call = "DL1ABC".into();
    assert_eq!(run(&mut rc, &mut ctx, "//del sub/*.txt"), "<Paxon>: Erst mit //sys anmelden.\r");
}
