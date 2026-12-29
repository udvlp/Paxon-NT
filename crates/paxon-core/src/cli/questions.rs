//! What `--setup-core` and `--setup-paxnet` share: the settings read, changed by the answers and
//! written with the service of theirs, and the questions about the language and the access for
//! windows on other computers. Nothing is written before the last yes.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::Path;

use config::Config;
use i18n::Language;
use paxon_engine::setup;
use paxon_link::clients::{Clients, is_name, same_name};
use paxon_link::relay::client::parse_url;
use paxon_link::transport::listen_address;
use paxon_system::service::{self, Manage, Scope, Setup};

use super::ask::Ask;
use super::{apply, status};

/// The address for every network of the computer, and the relay offered.
pub(super) const ALL_NETWORKS: &str = "0.0.0.0:7040";
pub(super) const RELAY: &str = "wss://relay.paxon.app";

/// What was answered.
#[derive(Debug)]
pub(super) struct Answers {
    pub config: Config,
    /// The name of a new key for a window or the app.
    pub client: Option<String>,
}

/// The settings before the questions.
pub(super) struct Before {
    pub config: Config,
    /// The names of the keys there are.
    pub clients: Vec<String>,
    /// They are those of the system service.
    pub system: bool,
}

/// Asks `questions` for `command` (None: the user does not want it) and sets up `settings` with
/// the service of theirs; `next_steps` is what else is to be done, in German or English.
pub(super) fn run(
    settings: &Path,
    command: &str,
    questions: impl FnOnce(&mut Ask<'_>, Before) -> Result<Option<Answers>, String>,
    next_steps: impl FnOnce(&Config, bool) -> String,
) -> Result<(), String> {
    apply::possible(settings, command)?;
    let system = apply::scope_of(settings) == Some(Scope::System);
    let before = std::fs::read_to_string(settings).ok();
    let config = readable(settings, before.is_some())?;
    let clients = Clients::load(&paxon_base::paths::clients_path(settings)).unwrap_or_default();
    let clients = clients.clients.iter().map(|c| c.name.clone()).collect();

    let (mut input, mut out) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut ask = Ask::new(&mut input, &mut out, false);
    ask.say(&format!("{}\n", settings.display()));
    let Some(Answers { config, client }) = questions(&mut ask, Before { config, clients, system })?
    else {
        println!("{}", ask.t("nothing changed", "nichts geändert"));
        return Ok(());
    };
    if std::fs::read_to_string(settings).ok() != before {
        return Err(ask
            .t(
                "the settings have been changed meanwhile, by a window or a sysop; start again",
                "Die Einstellungen wurden inzwischen geändert, von einem Fenster oder einem \
                 Sysop; fang noch einmal an",
            )
            .into());
    }
    let german = ask.german;
    drop((input, out));

    // (the account and the folder of the system service come with it)
    let scope = apply::scope_of(settings);
    let install = |s: Scope| {
        let said = service::manage(Manage::Install, &Setup::here(Some(s), None, None)?)?;
        println!("{said}");
        Ok::<(), String>(())
    };
    if let Some(s) = scope.filter(|_| system && !settings.parent().is_some_and(Path::is_dir)) {
        install(s)?;
    }
    let ran = apply::apply(settings, || write(settings, &config))?;
    println!("\n{}", settings.display());
    if let Some(name) = &client {
        super::add_client(settings, name, true)?;
    }
    if let Some(s) = scope {
        if !ran {
            if service::installed(s) { service::start(s)? } else { install(s)? }
        }
        println!();
        status::wait_and_print(settings);
    }
    println!("\n{}", next_steps(&config, german));
    Ok(())
}

/// The settings there are. Err: something in them would be lost.
fn readable(settings: &Path, there: bool) -> Result<Config, String> {
    if !there {
        // (a file that is there and cannot be read is no new one)
        return match std::fs::metadata(settings) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(format!("{}: {e}", settings.display())),
            Ok(_) => Err(format!("{}: cannot be read", settings.display())),
        };
    }
    let mend = "\nmend that first: paxon-core --edit";
    let loaded = Config::load_core_tolerant(settings)
        .map_err(|e| format!("{}: {e}{mend}", settings.display()))?;
    if loaded.newer.is_some() {
        return Err(format!("{}: written by a newer version", settings.display()));
    }
    let text = std::fs::read_to_string(settings).unwrap_or_default();
    let unknown = config::unknown_keys(&text).unwrap_or_default();
    let mut lost: Vec<String> = loaded.warnings.iter().map(|w| w.to_string()).collect();
    lost.extend(unknown.iter().map(|k| format!("{k}: no setting of this name")));
    if lost.is_empty() { Ok(loaded.value) } else { Err(lost.join("\n") + mend) }
}

/// Writes the core's settings of `new`; the run state is what the core has left.
fn write(settings: &Path, new: &Config) -> Result<(), String> {
    let write = || {
        let text = new.settings_toml()?;
        let now = if settings.exists() { Config::load_core(settings)? } else { Config::default() };
        now.with_core_settings(&text)?.value.save_core(settings)
    };
    write().map_err(|e: config::Error| format!("{}: {e}", settings.display()))
}

/// The language of the questions and of the core.
pub(super) fn language(ask: &mut Ask<'_>, c: &mut Config) -> Result<(), String> {
    let set = Language::from_code(&c.general.language);
    let system = setup::system_language().and_then(Language::from_code);
    let default = set.or(system).unwrap_or(Language::English).code().to_lowercase();
    let all = "Language / Sprache (de, en, fr, es, it, pt, nl)";
    let lang = ask.until(all, &default, |l| Language::from_code(l).ok_or("de, en, ..."))?;
    c.general.language = lang.code().to_lowercase();
    ask.german = lang == Language::German;
    ask.say(ask.t(
        "\nEnter takes the answer in brackets. Nothing is written before the end.\n",
        "\nEnter nimmt die Antwort in Klammern. Geschrieben wird erst am Ende.\n",
    ));
    Ok(())
}

/// How windows and the app reach the core; the name of a new key.
pub(super) fn access(
    ask: &mut Ask<'_>,
    c: &mut Config,
    clients: &[String],
) -> Result<Option<String>, String> {
    let g = &mut c.general;
    let default = match (g.listen.is_empty(), g.relay.is_empty()) {
        (true, true) => 'n',
        (false, true) => 'l',
        (true, false) => 'r',
        (false, false) => 'b',
    };
    let q = ask.t(
        "Paxon on another computer or phone: n = no access, l = in the own network,\n\
         r = from everywhere over a relay, b = both",
        "Paxon auf einem anderen Rechner oder Telefon: n = kein Zugang, l = im eigenen Netz,\n\
         r = von überall über ein Relay, b = beides",
    );
    let way = ask.letter(q, "nlrb", default)?;
    match (way, g.listen.is_empty()) {
        ('l' | 'b', true) => g.listen = ALL_NETWORKS.into(),
        ('n' | 'r', false) => g.listen.clear(),
        _ => {}
    }
    if matches!(way, 'r' | 'b') {
        ask.say(ask.t(
            "  privacy policy of relay.paxon.app: https://paxon.app/en/privacy.html#relay",
            "  Datenschutz von relay.paxon.app: https://paxon.app/datenschutz.html#relay",
        ));
        let default = if g.relay.is_empty() { RELAY } else { &g.relay };
        let why =
            ask.t("no address of a relay (wss://...)", "keine Adresse eines Relays (wss://...)");
        g.relay =
            ask.until("Relay", default, |l| parse_url(l).map(|_| l.to_string()).map_err(|_| why))?;
    } else {
        g.relay.clear();
    }
    if way == 'n' {
        return Ok(None);
    }
    if !clients.is_empty() {
        ask.say(&format!(
            "  {} {}",
            ask.t("keys there are:", "vorhandene Schlüssel:"),
            clients.join(", ")
        ));
    }
    let q = ask.t("Name of a new key (- for none)", "Name eines neuen Schlüssels (- für keinen)");
    let taken = ask.t("this name has a key", "diesen Namen hat schon ein Schlüssel");
    let no_name = ask.t("no key can have this name", "so kann kein Schlüssel heißen");
    let default = if clients.is_empty() { "paxon" } else { "-" };
    ask.until(q, default, |l| {
        if clients.iter().any(|c| same_name(c, l)) {
            return Err(taken);
        }
        if !is_name(l) {
            return Err(no_name);
        }
        Ok(Some(l.to_string()).filter(|l| l != "-"))
    })
}

/// The last question, after what is to be written.
pub(super) fn sure(ask: &mut Ask<'_>) -> Result<bool, String> {
    let sure = ask.t("\nWrite this and use it", "\nSo schreiben und damit arbeiten");
    ask.yes(sure, true)
}

/// The port windows on other computers come in at, for a firewall ("7040/tcp").
pub(super) fn listen_port(c: &Config) -> Option<String> {
    let listen = listen_address(&c.general.listen);
    listen.rsplit_once(':').map(|(_, port)| format!("{port}/tcp"))
}

/// What a firewall must let in, a line; empty without `open`.
pub(super) fn firewall(open: &[String], german: bool) -> String {
    let ports = open.join(", ");
    match german {
        _ if open.is_empty() => String::new(),
        false => format!("A firewall must let in: {ports}\n"),
        true => format!("Eine Firewall muss durchlassen: {ports}\n"),
    }
}

/// Where a window finds the core in the own network, a line: the access line does not say it.
/// Empty if only this computer reaches it, or its address is not known.
pub(super) fn address_line(c: &Config, german: bool) -> String {
    match address_for_windows(&c.general.listen, own_address) {
        None => String::new(),
        Some(at) if german => format!("Adresse für das Fenster, neben der Zugangszeile: {at}\n"),
        Some(at) => format!("Address for the window, besides the access line: {at}\n"),
    }
}

/// The address of `listen` for others; for every network that of this computer, `own`.
fn address_for_windows(listen: &str, own: impl Fn() -> Option<IpAddr>) -> Option<String> {
    let listen = listen_address(listen);
    if listen.is_empty() {
        return None;
    }
    // (a name stays one)
    let Ok(at) = listen.parse::<SocketAddr>() else { return Some(listen) };
    let ip = if at.ip().is_unspecified() { own()? } else { at.ip() };
    (!ip.is_loopback()).then(|| SocketAddr::new(ip, at.port()).to_string())
}

/// The address of this computer in the network its way out goes through; nothing is sent (a UDP
/// socket only looks up the route, to an address of documentation).
fn own_address() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_lost_that_cannot_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        assert!(readable(&file, false).is_ok());
        for text in ["[general\n", "[general]\nlanguge = 1\n", "[[devices]]\ntype = \"new\"\n"] {
            std::fs::write(&file, text).unwrap();
            assert!(readable(&file, true).unwrap_err().contains("--edit"), "{text}");
        }
    }

    #[test]
    fn the_address_for_a_window() {
        let of = |listen: &str| address_for_windows(listen, || "192.0.2.34".parse().ok());
        assert_eq!(of(""), None);
        assert_eq!(of(ALL_NETWORKS).as_deref(), Some("192.0.2.34:7040"));
        assert_eq!(of("[::]:4711").as_deref(), Some("192.0.2.34:4711"));
        assert_eq!(of("192.0.2.7").as_deref(), Some("192.0.2.7:7040"));
        assert_eq!(of("shack.example.org").as_deref(), Some("shack.example.org:7040"));
        assert_eq!(of("127.0.0.1:7040"), None);
        assert_eq!(address_for_windows(ALL_NETWORKS, || None), None);
    }
}
