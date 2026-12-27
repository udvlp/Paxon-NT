//! `--setup-paxnet`: PaxNet set up by questions, in German or English: language, callsign,
//! ports, neighbours, greeting, sysop and the access for a window. What is set already is the
//! answer proposed, and what is not asked for stays. Nothing is written before the last yes.

use std::path::Path;

use config::{
    AATIS_MODES, AxudpSettings, AxudpUsersSettings, Config, Device, DeviceKind, DirewolfSettings,
    NODE_MIN_PASSWORD, NodeSettings, PttMethod, SoundmodemSettings, TncSettings,
};
use i18n::Language;
use paxon_engine::check::{self, PortLine};
use paxon_engine::setup;
use paxon_link::clients::Clients;
use paxon_link::relay::client::parse_url;
use paxon_system::service::{self, Manage, Scope, Setup};
use paxtypes::Callsign;

use super::ask::Ask;
use super::hardware::{Entry, Found};
use super::{apply, check as cli_check, status};

/// The address for every network of the computer, and the relay offered.
const ALL_NETWORKS: &str = "0.0.0.0:7040";
const RELAY: &str = "wss://relay.paxon.app";

/// What was answered.
#[derive(Debug)]
struct Answers {
    config: Config,
    /// The name of a new key for a window or the app.
    client: Option<String>,
}

/// Asks, and sets PaxNet up in `settings` with its service.
pub(super) fn run(settings: &Path) -> Result<(), String> {
    apply::possible(settings, "--setup-paxnet")?;
    let system = apply::scope_of(settings) == Some(Scope::System);
    let before = std::fs::read_to_string(settings).ok();
    let config = readable(settings, before.is_some())?;
    let clients = Clients::load(&paxon_base::paths::clients_path(settings)).unwrap_or_default();
    let names: Vec<String> = clients.clients.iter().map(|c| c.name.clone()).collect();

    let (mut input, mut out) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut ask = Ask::new(&mut input, &mut out, false);
    ask.say(&format!("{}\n", settings.display()));
    let Some(Answers { config, client }) =
        questions(&mut ask, config, &Found::here(), &names, system)?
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

/// All questions; None: the user does not want it.
fn questions(
    ask: &mut Ask<'_>,
    mut c: Config,
    found: &Found,
    clients: &[String],
    system: bool,
) -> Result<Option<Answers>, String> {
    language(ask, &mut c)?;
    ask.say(ask.t(
        "\nEnter takes the answer in brackets. Nothing is written before the end.\n",
        "\nEnter nimmt die Antwort in Klammern. Geschrieben wird erst am Ende.\n",
    ));
    // (those written as lines name a port by its number: once in the list they name it itself)
    paxon_engine::beacons::take_lines(&mut c);
    let mut node = take_node(&mut c);
    calls(ask, &mut node)?;
    ports(ask, &mut c, &mut node, found)?;
    neighbours(ask, &c, &mut node)?;
    texts(ask, &mut node)?;
    let client = access(ask, &mut c, clients)?;
    node.normalize();
    c.devices.push(Device::new(DeviceKind::Node(node)));
    config::number_soundmodems(c.devices.iter_mut().map(|d| &mut d.kind));

    summary(ask, &c, system);
    let sure = ask.t("\nWrite this and use it", "\nSo schreiben und damit arbeiten");
    let sure = ask.yes(sure, true)?;
    Ok(sure.then_some(Answers { config: c, client }))
}

/// The settings of PaxNet out of the devices, to go back as the last of them.
fn take_node(c: &mut Config) -> NodeSettings {
    let is_node = |d: &Device| matches!(d.kind, DeviceKind::Node(_));
    let places: Vec<usize> = (0..c.devices.len()).filter(|&i| is_node(&c.devices[i])).collect();
    // (one that is switched on before another)
    let place = places.iter().find(|&&i| !c.devices[i].disabled).or(places.first());
    let node = match place.map(|&i| c.devices[i].kind.clone()) {
        Some(DeviceKind::Node(n)) => Some(n),
        _ => None,
    };
    // the ports keep the numbers they have, with PaxNet its place among the devices for one
    // that has none; from now on every port has its own, so that none shifts
    let mut node = node.unwrap_or_default();
    for p in check::ports(c).iter().filter(|p| p.info.is_some()) {
        if node.port_number(&p.name).is_none() {
            let taken = node.numbered_ports().any(|(n, _)| n == p.number);
            let keep = !places.is_empty() && !taken;
            let number = if keep { p.number } else { free_number(&node) };
            node.set_port_number(&p.name, number);
        }
    }
    c.devices.retain(|d| !is_node(d));
    node
}

/// The devices as ports with the numbers `node` gives them.
fn lines(c: &Config, node: &NodeSettings) -> Vec<PortLine> {
    let mut lines = check::ports(c);
    for l in lines.iter_mut().filter(|l| l.info.is_some()) {
        // (a new one: from 1 on)
        l.number = node.port_number(&l.name).unwrap_or_else(|| free_number(node));
    }
    lines
}

fn free_number(node: &NodeSettings) -> u32 {
    (1..).find(|n| node.numbered_ports().all(|(m, _)| m != *n)).unwrap_or(1)
}

fn language(ask: &mut Ask<'_>, c: &mut Config) -> Result<(), String> {
    let set = Language::from_code(&c.general.language);
    let system = setup::system_language().and_then(Language::from_code);
    let default = set.or(system).unwrap_or(Language::English).code().to_lowercase();
    let all = "Language / Sprache (de, en, fr, es, it, pt, nl)";
    let lang = ask.until(all, &default, |l| Language::from_code(l).ok_or("de, en, ..."))?;
    c.general.language = lang.code().to_lowercase();
    ask.german = lang == Language::German;
    Ok(())
}

fn calls(ask: &mut Ask<'_>, node: &mut NodeSettings) -> Result<(), String> {
    let q = ask.t("Callsign of PaxNet, without SSID", "Rufzeichen von PaxNet, ohne SSID");
    let why = ask.t("no callsign without an SSID", "kein Rufzeichen ohne SSID");
    let base = |l: &str| Some(l.to_uppercase()).filter(|l| !l.contains('-') && is_call(l));
    node.call = ask.until(q, &node.call, |l| base(l).ok_or(why))?;
    let q = ask.t("First SSID", "Erste SSID");
    node.ssid_low = ask.number(q, 0..=15, node.ssid_low.into())? as u8;
    let q = ask.t("Last SSID", "Letzte SSID");
    let high = node.ssid_high.max(node.ssid_low);
    node.ssid_high = ask.number(q, node.ssid_low.into()..=15, high.into())? as u8;
    Ok(())
}

fn is_call(text: &str) -> bool {
    Callsign::parse(text).is_some()
}

/// The number after the letter in "r 2".
fn removing(line: &str) -> Option<u32> {
    line.to_lowercase().strip_prefix('r')?.trim().parse().ok()
}

/// What a list of things asks for.
enum Next {
    Add,
    Remove(u32),
    Done,
}

/// Asks for the next change of a list; `any`: there is something in it.
fn next(ask: &mut Ask<'_>, any: bool) -> Result<Next, String> {
    let q = match (any, ask.german) {
        (false, false) => "a = add, Enter = go on",
        (false, true) => "a = hinzufügen, Enter = weiter",
        (true, false) => "a = add, r NUMBER = remove, Enter = go on",
        (true, true) => "a = hinzufügen, r NUMMER = entfernen, Enter = weiter",
    };
    let why = ask.t("a, r with a number, or nothing", "a, r mit einer Nummer oder nichts");
    ask.until(q, "", |l| match l {
        "" => Ok(Next::Done),
        "a" | "A" => Ok(Next::Add),
        _ => removing(l).filter(|_| any).map(Next::Remove).ok_or(why),
    })
}

fn ports(
    ask: &mut Ask<'_>,
    c: &mut Config,
    node: &mut NodeSettings,
    found: &Found,
) -> Result<(), String> {
    loop {
        ask.say(ask.t("\nPorts:", "\nPorts:"));
        let all = lines(c, node);
        for l in &all {
            let off = if l.on { "" } else { ask.t("  (switched off)", "  (ausgeschaltet)") };
            // (PaxNet does not work on the others)
            let number = l.info.as_ref().map_or("-".to_string(), |_| l.number.to_string());
            ask.say(&format!("  {number:>2}  {}{off}", l.name));
        }
        if all.is_empty() {
            ask.say(ask.t("  none yet", "  noch keiner"));
        }
        let next = if all.is_empty() { Next::Add } else { next(ask, true)? };
        match next {
            Next::Done => return Ok(()),
            Next::Remove(n) => match all.iter().position(|l| l.info.is_some() && l.number == n) {
                None => ask.say(ask.t("  no such port", "  kein solcher Port")),
                Some(i) => {
                    c.devices.remove(i);
                    forget_beacons(c, &all[i]);
                    // (those of one name go on together)
                    if all.iter().filter(|l| l.name == all[i].name).count() == 1 {
                        forget(node, &all[i].name, n);
                    }
                }
            },
            Next::Add => add_port(ask, c, node, found)?,
        }
    }
}

/// Takes the beacons out that go out on the port `gone` alone, which is no device any more. (One
/// may name several ports, by what they have in common.)
fn forget_beacons(c: &mut Config, gone: &PortLine) {
    let left = check::ports(c);
    let on = |p: &PortLine, channel: &String| {
        p.info.as_ref().is_some_and(|i| i.is_in(std::slice::from_ref(channel)))
    };
    c.beacons.retain(|b| !on(gone, &b.channel) || left.iter().any(|p| on(p, &b.channel)));
}

/// Takes the port `name` with the number `number` out of all lists of PaxNet.
fn forget(node: &mut NodeSettings, name: &str, number: u32) {
    let lines =
        paxcore::node_lines(node).filter(|l| l.ports.as_ref().is_some_and(|p| p.contains(&number)));
    let gone: Vec<(&str, String)> = lines.map(|l| (l.list, l.line.to_string())).collect();
    for (list, line) in gone {
        let lines = match list {
            "beacons" => &mut node.beacons,
            "blocked" => &mut node.blocked,
            "links" => &mut node.links,
            "search" => &mut node.search,
            "convers" => &mut node.convers,
            "commands" => &mut node.commands,
            _ => &mut node.shared,
        };
        lines.retain(|l| *l != line);
    }
    for list in [
        &mut node.ports_off,
        &mut node.closed_ports,
        &mut node.find_ports,
        &mut node.netrom_ports,
        &mut node.dama_ports,
        &mut node.only_ports,
    ] {
        list.retain(|p| p != name);
    }
    node.port_numbers.retain(|l| l.trim().split_once(' ').is_none_or(|(_, p)| p.trim() != name));
}

fn add_port(
    ask: &mut Ask<'_>,
    c: &mut Config,
    node: &mut NodeSettings,
    found: &Found,
) -> Result<(), String> {
    ask.say(ask.t(
        "\n  1  AXUDP: another node or station over the Internet or the network\n  \
         2  TNC with KISS on a serial port\n  \
         3  TNC with 6PACK on a serial port\n  \
         4  sound card (soundmodem, 300, 1200 or 9600 baud)\n  \
         5  AATiS USB modem\n  \
         6  Direwolf, on this or another computer\n  \
         7  AXUDP user access: stations from any address, without entering them\n\
         Others, and all their other settings: paxon-core --edit, the guide PAXNET.md.",
        "\n  1  AXUDP: ein anderer Knoten oder eine Station über Internet oder Netzwerk\n  \
         2  TNC mit KISS an einem seriellen Port\n  \
         3  TNC mit 6PACK an einem seriellen Port\n  \
         4  Soundkarte (Soundmodem, 300, 1200 oder 9600 Baud)\n  \
         5  AATiS-USB-Modem\n  \
         6  Direwolf, auf diesem oder einem anderen Rechner\n  \
         7  AXUDP-Userzugang: Stationen von jeder Adresse, ohne sie einzutragen\n\
         Andere und alle weiteren Einstellungen: paxon-core --edit, Anleitung PAXNET.de.md.",
    ));
    let mut neighbour = None;
    let kind = match ask.number(ask.t("New port", "Neuer Port"), 1..=7, 1)? {
        1 => DeviceKind::Axudp(axudp(ask, &mut neighbour)?),
        2 => DeviceKind::Kiss(tnc(ask, found)?),
        3 => DeviceKind::Sixpack(tnc(ask, found)?),
        4 => DeviceKind::Soundmodem(soundmodem(ask, found)?),
        5 => DeviceKind::Aatis(aatis(ask, found)?),
        6 => DeviceKind::Direwolf(direwolf(ask)?),
        _ => DeviceKind::AxudpUsers(user_access(ask)?),
    };
    c.devices.push(Device::new(kind));
    let all = lines(c, node);
    let Some((new, others)) = all.split_last() else { return Ok(()) };
    if others.iter().any(|o| o.name == new.name) {
        ask.say(&format!("  {}: {}", new.name, ask.t("is there already", "gibt es schon")));
        c.devices.pop();
        return Ok(());
    }
    node.set_port_number(&new.name, new.number);
    if let Some(call) = neighbour {
        node.links.push(format!("{} {call}", new.number));
        let q = ask.t("May only nodes connect over it", "Dürfen darüber nur Knoten connecten");
        if ask.yes(q, true)? {
            node.closed_ports.push(new.name.clone());
        }
    }
    Ok(())
}

fn axudp(ask: &mut Ask<'_>, neighbour: &mut Option<String>) -> Result<AxudpSettings, String> {
    let q = ask.t(
        "Callsign of the other node (empty: it is none)",
        "Rufzeichen des anderen Knotens (leer: es ist keiner)",
    );
    let why = ask.t("no callsign", "kein Rufzeichen");
    let call = ask.until(q, "", |l| {
        let call = l.to_uppercase();
        if call.is_empty() || is_call(&call) { Ok(call) } else { Err(why) }
    })?;
    let q =
        ask.t("Its name on the Internet or address", "Sein Name im Internet oder seine Adresse");
    let host = word(ask, q, "")?;
    let defaults = AxudpSettings::default();
    let q = ask.t("Its UDP port", "Sein UDP-Port");
    let remote_port = ask.number(q, 1..=65535, defaults.remote_port)?;
    let q = ask.t("Own UDP port", "Eigener UDP-Port");
    let local_port = ask.number(q, 1..=65535, defaults.local_port)?;
    let name = if call.is_empty() { host.clone() } else { call.clone() };
    *neighbour = Some(call).filter(|c| !c.is_empty());
    Ok(AxudpSettings { host, name, remote_port, local_port, ..defaults })
}

fn user_access(ask: &mut Ask<'_>) -> Result<AxudpUsersSettings, String> {
    let defaults = AxudpUsersSettings::default();
    let q = ask.t("Own UDP port", "Eigener UDP-Port");
    let local_port = ask.number(q, 1..=65535, defaults.local_port)?;
    Ok(AxudpUsersSettings { local_port, ..defaults })
}

/// An answer of one word.
fn word(ask: &mut Ask<'_>, question: &str, default: &str) -> Result<String, String> {
    let why = ask.t("one word", "ein Wort");
    ask.until(question, default, |l| {
        if l.is_empty() || l.contains(char::is_whitespace) { Err(why) } else { Ok(l.to_string()) }
    })
}

/// One of `entries` by its number, or typed.
fn pick(
    ask: &mut Ask<'_>,
    question: &str,
    entries: &[Entry],
    may_be_empty: bool,
) -> Result<String, String> {
    for (i, (name, also)) in entries.iter().enumerate() {
        let also = also.as_ref().map(|a| format!("  ({a})")).unwrap_or_default();
        ask.say(&format!("  {}  {name}{also}", i + 1));
    }
    let how = if entries.is_empty() {
        ask.t("none found: type the name", "keiner gefunden: Name eintippen")
    } else {
        ask.t("number or name", "Nummer oder Name")
    };
    let how = if may_be_empty {
        format!("{how}, {}", ask.t("empty: the first one", "leer: der erste"))
    } else {
        how.to_string()
    };
    let default = if entries.is_empty() || may_be_empty { "" } else { "1" };
    let why = ask.t("a number of the list or a name", "eine Nummer der Liste oder ein Name");
    ask.until(&format!("{question} ({how})"), default, |l| match l.parse::<usize>() {
        Ok(n) => n.checked_sub(1).and_then(|n| entries.get(n)).map(|e| e.0.clone()).ok_or(why),
        Err(_) if l.is_empty() && !may_be_empty => Err(why),
        Err(_) => Ok(l.to_string()),
    })
}

/// The TX delay, asked in milliseconds, in the 10 ms of the settings.
fn tx_delay(ask: &mut Ask<'_>, default: u32) -> Result<u32, String> {
    let q = ask.t(
        "TX delay in ms, from keying to the data",
        "TX-Delay in ms, vom Tasten bis zu den Daten",
    );
    Ok(ask.number(q, 0..=2550, default * 10)?.div_ceil(10))
}

fn serial_port(ask: &mut Ask<'_>, found: &Found) -> Result<String, String> {
    let q = ask.t("Serial port", "Serieller Port");
    pick(ask, q, &found.serial, false)
}

fn tnc(ask: &mut Ask<'_>, found: &Found) -> Result<TncSettings, String> {
    let d = TncSettings::default();
    let port = serial_port(ask, found)?;
    let q = ask.t(
        "Baud rate between computer and TNC, not on the air",
        "Baudrate zwischen Rechner und TNC, nicht auf Funk",
    );
    let baudrate = ask.number(q, 50..=4_000_000, d.baudrate)?;
    let tx_delay = tx_delay(ask, d.tx_delay)?;
    Ok(TncSettings { port, baudrate, tx_delay, ..d })
}

/// One of the modes `of`.
fn mode(ask: &mut Ask<'_>, of: &[u32], default: u32) -> Result<u32, String> {
    let names: Vec<String> = of.iter().map(u32::to_string).collect();
    let why = ask.t("one of these", "eine davon");
    let q =
        format!("{} ({})", ask.t("Baud rate on the air", "Baudrate auf Funk"), names.join(", "));
    ask.until(&q, &default.to_string(), |l| l.parse().ok().filter(|m| of.contains(m)).ok_or(why))
}

fn aatis(ask: &mut Ask<'_>, found: &Found) -> Result<TncSettings, String> {
    let d = TncSettings::default();
    let port = pick(ask, "Modem", &found.modems, true)?;
    let baudrate = mode(ask, &AATIS_MODES, d.baudrate)?;
    let tx_delay = tx_delay(ask, d.tx_delay)?;
    Ok(TncSettings { port, baudrate, tx_delay, ..d })
}

fn soundmodem(ask: &mut Ask<'_>, found: &Found) -> Result<SoundmodemSettings, String> {
    let d = SoundmodemSettings::default();
    let q = ask.t("Sound card for receiving", "Soundkarte zum Empfangen");
    let input = pick(ask, q, &found.inputs, false)?;
    let q = ask.t("Sound card for sending", "Soundkarte zum Senden");
    let output = pick(ask, q, &found.outputs, false)?;
    let baudrate = mode(ask, &[300, 1200, 9600], d.baudrate)?;
    let q = ask.t(
        "Keying: v = VOX, r = RTS, d = DTR of a serial port, c = CM108 sound chip",
        "Tasten: v = VOX, r = RTS, d = DTR eines seriellen Ports, c = Soundchip CM108",
    );
    let (ptt, ptt_port) = match ask.letter(q, "vrdc", 'v')? {
        'r' => (PttMethod::Rts, serial_port(ask, found)?),
        'd' => (PttMethod::Dtr, serial_port(ask, found)?),
        'c' => (PttMethod::Cm108, pick(ask, "CM108", &found.cm108, true)?),
        _ => (PttMethod::None, String::new()),
    };
    let tx_delay = tx_delay(ask, d.tx_delay)?;
    Ok(SoundmodemSettings { input, output, baudrate, ptt, ptt_port, tx_delay, ..d })
}

fn direwolf(ask: &mut Ask<'_>) -> Result<DirewolfSettings, String> {
    let d = DirewolfSettings::default();
    let q = ask.t("Computer Direwolf runs on", "Rechner, auf dem Direwolf läuft");
    let host = word(ask, q, &d.host)?;
    let q = ask.t("Its KISS port (KISSPORT)", "Sein KISS-Port (KISSPORT)");
    let port = ask.number(q, 1..=65535, d.port)?;
    Ok(DirewolfSettings { host, port, ..d })
}

fn neighbours(ask: &mut Ask<'_>, c: &Config, node: &mut NodeSettings) -> Result<(), String> {
    loop {
        ask.say(ask.t(
            "\nNeighbours (other nodes and mailboxes):",
            "\nNachbarn (andere Knoten und Mailboxen):",
        ));
        for (i, l) in node.links.iter().enumerate() {
            ask.say(&format!("  {:>2}  Port {l}", i + 1));
        }
        if node.links.is_empty() {
            ask.say(ask.t("  none", "  keine"));
        }
        match next(ask, !node.links.is_empty())? {
            Next::Done => return Ok(()),
            Next::Remove(n) => {
                let n = n as usize;
                if (1..=node.links.len()).contains(&n) {
                    node.links.remove(n - 1);
                }
            }
            Next::Add => {
                let link = neighbour(ask, c, node)?;
                node.links.push(link);
            }
        }
    }
}

/// A line of [`NodeSettings::links`].
fn neighbour(ask: &mut Ask<'_>, c: &Config, node: &mut NodeSettings) -> Result<String, String> {
    let q = ask.t(
        "Its callsign, with its SSID if it has one",
        "Sein Rufzeichen, mit SSID, falls es eine hat",
    );
    let why = ask.t("no callsign", "kein Rufzeichen");
    let call = ask.until(q, "", |l| Some(l.to_uppercase()).filter(|l| is_call(l)).ok_or(why))?;
    let numbers: Vec<u32> =
        lines(c, node).iter().filter(|l| l.info.is_some()).map(|l| l.number).collect();
    let q = ask.t("Number of the port it is heard on", "Nummer des Ports, auf dem es zu hören ist");
    let why = ask.t("no such port", "kein solcher Port");
    let first = numbers.first().map(u32::to_string).unwrap_or_default();
    let port =
        ask.until(q, &first, |l| l.parse().ok().filter(|n| numbers.contains(n)).ok_or(why))?;
    let q = ask.t("Digipeaters on the way (empty: none)", "Digipeater auf dem Weg (leer: keine)");
    let why = ask.t("callsigns with spaces between them", "Rufzeichen mit Leerzeichen dazwischen");
    let way = ask.until(q, "", |l| {
        let way = l.to_uppercase();
        if way.split_whitespace().all(is_call) { Ok(way) } else { Err(why) }
    })?;
    let q = ask.t(
        "Protocol: f = FlexNet, n = NET/ROM, i = INP3, l = none (a mailbox)",
        "Protokoll: f = FlexNet, n = NET/ROM, i = INP3, l = keines (eine Mailbox)",
    );
    let kind = match ask.letter(q, "fnil", 'f')? {
        'n' => " NETROM",
        'i' => " INP3",
        'l' => " LOCAL",
        _ => "",
    };
    if matches!(kind, " NETROM" | " INP3") && node.alias.is_empty() {
        let q = ask.t(
            "Alias of PaxNet in NET/ROM, up to 6 characters",
            "Alias von PaxNet in NET/ROM, bis 6 Zeichen",
        );
        node.alias = word(ask, q, "")?;
    }
    let way = way.split_whitespace().map(|d| format!(" {d}")).collect::<String>();
    Ok(format!("{port} {call}{way}{kind}"))
}

fn texts(ask: &mut Ask<'_>, node: &mut NodeSettings) -> Result<(), String> {
    ask.say("");
    // (one of several lines stays unless another is typed)
    let one_line = !node.greeting.contains('\n');
    let default = if one_line { node.greeting.clone() } else { "...".to_string() };
    let q = ask.t("Greeting (- for none)", "Begrüßung (- für keine)");
    let greeting = ask.text(q, &default)?;
    if one_line || greeting != default {
        node.greeting = greeting;
    }

    let has = node.sysop().is_some();
    ask.say(ask.t(
        "\nWith a password a sysop changes the settings over the air; here in the terminal\n\
         paxon-core --node needs none.",
        "\nMit einem Passwort ändert ein Sysop die Einstellungen über Funk; hier im Terminal\n\
         braucht paxon-core --node keines.",
    ));
    let (q, of, default) = match (has, ask.german) {
        (true, false) => {
            ("Sysop password: k = keep it, g = make a new one, t = type one, n = none", "kgtn", 'k')
        }
        (true, true) => (
            "Sysop-Passwort: k = behalten, g = neues erzeugen, t = selbst eintippen, n = keines",
            "kgtn",
            'k',
        ),
        (false, false) => ("Sysop password: g = make one, t = type one, n = none", "gtn", 'n'),
        (false, true) => {
            ("Sysop-Passwort: g = erzeugen, t = selbst eintippen, n = keines", "gtn", 'n')
        }
    };
    match ask.letter(q, of, default)? {
        'g' => {
            node.sysop_password = new_password()?;
            ask.say(&format!("  {}", node.sysop_password));
            ask.say(ask.t("  keep it: the sysop needs it", "  aufheben: Der Sysop braucht es"));
        }
        't' => {
            let q = ask.t("Password", "Passwort");
            let why = ask.t(
                "at least 20 letters, digits and signs, without spaces and umlauts",
                "mindestens 20 Buchstaben, Ziffern und Zeichen, ohne Leerzeichen und Umlaute",
            );
            node.sysop_password = ask.until(q, "", |l| {
                let fits = l.len() >= NODE_MIN_PASSWORD && l.chars().all(|c| c.is_ascii_graphic());
                if fits { Ok(l.to_string()) } else { Err(why) }
            })?;
        }
        'n' => node.sysop_password.clear(),
        _ => {}
    }
    Ok(())
}

/// A password for the sysop: letters and digits nobody mixes up.
fn new_password() -> Result<String, String> {
    const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut random = [0; 40];
    getrandom::fill(&mut random).map_err(|e| e.to_string())?;
    Ok(random.iter().map(|r| LETTERS[usize::from(r % 32)] as char).collect())
}

/// How windows and the app reach the core; the name of a new key.
fn access(ask: &mut Ask<'_>, c: &mut Config, clients: &[String]) -> Result<Option<String>, String> {
    let g = &mut c.general;
    let default = match (g.listen.is_empty(), g.relay.is_empty()) {
        (true, true) => 'n',
        (false, true) => 'l',
        (true, false) => 'r',
        (false, false) => 'b',
    };
    ask.say("");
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
    let why = ask.t("this name has a key", "diesen Namen hat schon ein Schlüssel");
    let default = if clients.is_empty() { "paxon" } else { "-" };
    ask.until(q, default, |l| {
        let taken = clients.iter().any(|c| c.eq_ignore_ascii_case(l));
        if taken { Err(why) } else { Ok(Some(l.to_string()).filter(|l| l != "-")) }
    })
}

/// What is to be written, and what is wrong with it.
fn summary(ask: &mut Ask<'_>, c: &Config, system: bool) {
    ask.say("\n----------------------------------------");
    if let Some(p) = check::paxnet(c) {
        ask.say(&format!("PaxNet: {p}"));
    }
    for p in check::ports(c).iter().filter(|p| p.kind != "node") {
        ask.say(&format!("  {:>2}  {}", p.number, p.name));
    }
    let node = c.running_paxnet();
    for l in node.map(|n| n.links.as_slice()).unwrap_or_default() {
        ask.say(&format!("  {}: Port {l}", ask.t("neighbour", "Nachbar")));
    }
    let mut found = check::check(c);
    found.extend(cli_check::serial_ports(c, system));
    if !found.is_empty() {
        ask.say(ask.t("\nLook at this:", "\nAuffällig:"));
    }
    for f in found {
        ask.say(&format!("- {f}"));
    }
}

/// What else is to be done.
fn next_steps(c: &Config, german: bool) -> String {
    let mut open: Vec<String> = Vec::new();
    for d in c.devices.iter().filter(|d| !d.disabled) {
        match &d.kind {
            DeviceKind::Axudp(a) => open.push(format!("{}/udp", a.local_port)),
            DeviceKind::AxudpUsers(a) => open.push(format!("{}/udp", a.local_port)),
            _ => {}
        }
    }
    open.sort();
    let listen = paxon_link::transport::listen_address(&c.general.listen);
    if let Some((_, port)) = listen.rsplit_once(':') {
        open.push(format!("{port}/tcp"));
    }
    open.dedup();
    let mut t = String::new();
    if !open.is_empty() {
        let open = open.join(", ");
        t += &match german {
            false => format!("A firewall must let in: {open}\n"),
            true => format!("Eine Firewall muss durchlassen: {open}\n"),
        };
    }
    t += if german {
        "Der Prompt von PaxNet: paxon-core --node RUFZEICHEN, der Zustand: paxon-core --status"
    } else {
        "The prompt of PaxNet: paxon-core --node CALLSIGN, how it does: paxon-core --status"
    };
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answers `input` to the questions about `c`; what was asked.
    fn asked(
        c: Config,
        clients: &[&str],
        input: &str,
    ) -> (Result<Option<Answers>, String>, String) {
        let found = Found {
            serial: vec![("/dev/serial/by-id/tnc".into(), Some("/dev/ttyUSB0".into()))],
            inputs: vec![("USB".into(), None)],
            outputs: vec![("USB".into(), None)],
            ..Found::default()
        };
        let clients: Vec<String> = clients.iter().map(|c| c.to_string()).collect();
        let (mut input, mut out) = (input.as_bytes(), Vec::new());
        let mut ask = Ask::new(&mut input, &mut out, false);
        let answers = questions(&mut ask, c, &found, &clients, false);
        (answers, String::from_utf8(out).unwrap())
    }

    fn node(c: &Config) -> &NodeSettings {
        c.running_paxnet().unwrap()
    }

    /// Every line is an answer, what is behind "#" what for.
    fn answers(lines: &str) -> String {
        lines.lines().map(|l| l.split('#').next().unwrap().trim().to_string() + "\n").collect()
    }

    const FIRST: &str = "de         # language
        db0xyz-1               # not with an SSID
        db0xyz
        0
        3
        2                      # KISS
        1                      # the serial port found
        19200
        300
        a
        1                      # AXUDP
        db0abc
        db0abc.example.org
        10093
        10094
        j                      # only nodes
        a                      # once more: is there already
        1
        db0abc
        x
        1
        10094
                               # no more ports
        a                      # a neighbour
        db0def-8
        7                      # no such port
        1
        DB0GHI
        l
                               # no more neighbours
        Hallo
        g                      # a sysop password
        b                      # network and relay
                               # the usual relay
        laptop
        j";

    #[test]
    fn from_nothing() {
        let (done, said) = asked(Config::default(), &[], &answers(FIRST));
        let Answers { config: c, client } = done.unwrap().expect(&said);
        assert_eq!(client.as_deref(), Some("laptop"));
        assert_eq!(c.general.language, "de");
        assert_eq!((c.general.listen.as_str(), c.general.relay.as_str()), (ALL_NETWORKS, RELAY));
        let n = node(&c);
        assert_eq!((n.call.as_str(), n.ssid_low, n.ssid_high), ("DB0XYZ", 0, 3));
        let numbers = ["1 KISS:/dev/serial/by-id/tnc:0", "2 AXUDP10094 DB0ABC"];
        assert_eq!(n.port_numbers, numbers);
        assert_eq!(n.links, ["2 DB0ABC", "1 DB0DEF-8 DB0GHI LOCAL"]);
        assert_eq!(n.closed_ports, ["AXUDP10094 DB0ABC"]);
        assert_eq!(n.greeting, "Hallo");
        assert!(n.sysop().is_some_and(|p| said.contains(p)));
        let DeviceKind::Kiss(t) = &c.devices[0].kind else { panic!("{c:?}") };
        assert_eq!((t.baudrate, t.tx_delay), (19200, 30));
        assert_eq!(c.devices.len(), 3);
        assert_eq!(check::check(&c), Vec::<String>::new());
        for part in [
            "kein Rufzeichen ohne SSID",
            "gibt es schon",
            "kein solcher Port",
            "Nachbar: Port 2 DB0ABC",
        ] {
            assert!(said.contains(part), "{part}\n{said}");
        }
        // and the settings file has it all
        let read = Config::from_toml(&c.settings_toml().unwrap()).unwrap();
        assert_eq!(node(&read), n);
    }

    /// The user access asks for its UDP port only; its port is there once.
    #[test]
    fn a_user_access() {
        let first = answers(FIRST);
        let c = asked(Config::default(), &[], &first).0.unwrap().unwrap().config;
        let more = "\n\n\n\n".to_string() + &"a\n7\n10094\n".repeat(2) + &"\n".repeat(20);
        let (done, said) = asked(c, &[], &more);
        let c = done.unwrap().expect(&said).config;
        let users = |k: &DeviceKind| match k {
            DeviceKind::AxudpUsers(a) => Some((a.local_port, a.direct)),
            _ => None,
        };
        let there: Vec<_> = c.devices.iter().filter_map(|d| users(&d.kind)).collect();
        assert_eq!(there, [(10094, false)]);
        let numbers = &node(&c).port_numbers;
        assert!(numbers.contains(&"3 AXUDP10094 users".to_string()), "{numbers:?}");
        assert!(said.contains("gibt es schon"));
        assert_eq!(check::check(&c), Vec::<String>::new());
        assert!(next_steps(&c, true).contains("durchlassen: 10094/udp"));
    }

    /// Enter to everything changes nothing but the numbers of the ports, which are written.
    #[test]
    fn once_more() {
        let text = r#"
            version = 1
            [general]
            language = "en"
            listen = "10.0.0.1:4711"
            [[beacons]]
            text = "a"
            channel = "AXUDP10093 A"
            [[beacons]]
            text = "both"
            channel = "AXUDP10093"
            [[devices]]
            type = "axudp"
            host = "a.example"
            name = "A"
            [[devices]]
            type = "node"
            call = "DB0XYZ"
            greeting = "one\ntwo"
            sysop_password = "12345678901234567890"
            links = ["0 DB0ABC", "2 DB0DEF"]
            beacons = ["10 2 QST :b", "10 * QST :all"]
            closed_ports = ["AXUDP10093 B", "AXUDP10093 A"]
            [[devices]]
            type = "axudp"
            host = "b.example"
            name = "B"
            [[devices]]
            type = "flexnet"
        "#;
        let c = Config::from_toml(text).unwrap();
        let (done, said) = asked(c.clone(), &["laptop"], &"\n".repeat(20));
        let Answers { config, client } = done.unwrap().expect(&said);
        assert_eq!(client, None);
        assert_eq!(config.general, c.general);
        let mut before = node(&c).clone();
        before.port_numbers = vec!["0 AXUDP10093 A".into(), "2 AXUDP10093 B".into()];
        // the beacons are in the list, with the names of their ports
        before.beacons.clear();
        let on = |c: &Config| c.beacons.iter().map(|b| b.channel.clone()).collect::<Vec<_>>();
        assert_eq!(on(&config), ["AXUDP10093 A", "AXUDP10093", "AXUDP10093 B", "*"]);
        assert_eq!(node(&config), &before);
        assert_eq!(config.devices.len(), 4);
        assert!(said.contains("  -  FlexNet"), "{said}");

        // a port goes with all that names it; the other keeps its number
        let input = "\n\n\n\nr 2\nr 9\n".to_string() + &"\n".repeat(20);
        let (done, said) = asked(c.clone(), &["laptop"], &input);
        let config = done.unwrap().expect(&said).config;
        let n = node(&config);
        assert_eq!(
            (&*n.links, &*n.port_numbers),
            (&["0 DB0ABC".to_string()][..], &["0 AXUDP10093 A".to_string()][..])
        );
        assert_eq!((n.beacons.len(), n.closed_ports.len()), (0, 1));
        assert_eq!(on(&config), ["AXUDP10093 A", "AXUDP10093", "*"]);
        assert_eq!(check::check(&config), Vec::<String>::new());
    }

    #[test]
    fn a_no_at_the_end_or_no_end() {
        let first = answers(FIRST);
        let no = first.strip_suffix("j\n").unwrap().to_string();
        assert!(matches!(asked(Config::default(), &[], &(no.clone() + "n\n")).0, Ok(None)));
        assert!(asked(Config::default(), &[], &no).0.is_err());
    }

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
}
