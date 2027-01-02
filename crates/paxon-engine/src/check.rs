//! The settings looked over for somebody who writes the file by hand ([`check`]): what the core
//! would pass over without a word, and the ports with the numbers and names PaxNet's settings
//! use. Its texts are English, for the console and the log.

use std::path::Path;

use config::{Config, Device, DeviceKind, NODE_MAX_PORT, NODE_MIN_PASSWORD, NodeSettings};
use paxcore::PortInfo;

use crate::specs::{device_spec, hostmode_port};

/// A device of the settings as a port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortLine {
    /// The number users, the lines of PaxNet and the monitor know it by.
    pub number: u32,
    /// The `type` of the device.
    pub kind: String,
    /// What it tells about itself; None: a port PaxNet cannot work on.
    pub info: Option<PortInfo>,
    /// Its name: with `info` the one in the lists of PaxNet's settings.
    pub name: String,
    pub on: bool,
}

impl std::fmt::Display for PortLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // (the port of PaxNet has a number nobody uses)
        match self.info.is_none() && self.kind == "node" {
            true => f.write_str(&self.name),
            false => write!(f, "port {} ({})", self.number, self.name),
        }
    }
}

/// The devices of the settings as ports, in their order there.
pub fn ports(c: &Config) -> Vec<PortLine> {
    let node = c.running_paxnet();
    let line = |(i, d): (usize, &Device)| {
        let info = device_spec(&d.kind).map(|s| s.info());
        let name = match (&info, &d.kind) {
            (Some(i), _) => i.node_id(),
            (None, DeviceKind::Node(_)) => "PaxNet".to_string(),
            (None, DeviceKind::HostmodeSerial(h)) => format!("hostmode {}", hostmode_port(h)),
            (None, DeviceKind::Pactor(p)) => format!("PACTOR {}", hostmode_port(&p.modem)),
            (None, DeviceKind::Addon(v)) => format!("{} {}", v.extension, v.input),
            (None, _) => "FlexNet".to_string(),
        };
        let set = info.as_ref().and_then(|_| node?.port_number(&name));
        PortLine {
            number: set.unwrap_or(i as u32),
            kind: kind(&d.kind),
            info,
            name,
            on: !d.disabled,
        }
    };
    c.devices.iter().enumerate().map(line).collect()
}

/// The `type` of a device in the settings file.
fn kind(k: &DeviceKind) -> String {
    let table = toml::Table::try_from(k).unwrap_or_default();
    table.get("type").and_then(toml::Value::as_str).unwrap_or_default().to_string()
}

/// PaxNet in one line: its calls and what it is set to do.
pub fn paxnet(c: &Config) -> Option<String> {
    let node = c.running_paxnet()?;
    let calls = node.calls();
    let (first, last) = (calls.first()?, calls.last()?);
    let calls = if first == last { first.to_string() } else { format!("{first} to {last}") };
    let sysop = if node.sysop().is_some() { "a sysop password" } else { "no sysop password" };
    Some(format!("{calls}, neighbours set: {}, {sysop}", node.links.len()))
}

/// The settings file as the core reads it, and what is wrong with it. Nothing is written. Err:
/// the core cannot read it at all.
pub fn check_file(path: &Path) -> Result<(Config, Vec<String>), String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let text = portable::fs::read_to_string(path).map_err(|e| fail(&e))?;
    let loaded = Config::load_core_tolerant(path).map_err(|e| fail(&e))?;
    let mut found = Vec::new();
    if let Some(format) = loaded.newer {
        found.push(format!("written by a newer version of Paxon NT (format {format})"));
    }
    found.extend(loaded.warnings.iter().map(|w| w.to_string()));
    let unknown = config::unknown_keys(&text).map_err(|e| fail(&e))?;
    found.extend(unknown.iter().map(|k| format!("{k}: no setting of this name")));
    // (a device that cannot be read is left out, so the places of the others may differ)
    found.extend(check(&loaded.value));
    found.extend(beacon_files(&loaded.value, path.parent().unwrap_or(Path::new(""))));
    Ok((loaded.value, found))
}

/// The files the beacons quote that cannot be read now; `data`: the folder of the settings.
fn beacon_files(c: &Config, data: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut look = |at: String, text: &str| {
        for f in paxcore::beacon_files(text).unwrap_or_default() {
            let path = crate::beacons::path(data, &f);
            if let Err(e) = crate::beacons::first_line(&path) {
                found.push(format!("{at}: {}: {e}", path.display()));
            }
        }
    };
    for (i, d) in c.devices.iter().enumerate().filter(|(_, d)| !d.disabled) {
        let DeviceKind::Node(n) = &d.kind else { continue };
        for l in &n.beacons {
            let text = l.split_once(':').map_or("", |l| l.1);
            look(format!("devices[{}].beacons: \"{l}\"", i + 1), text);
        }
    }
    for (i, b) in c.beacons.iter().enumerate().filter(|(_, b)| b.active) {
        look(format!("beacons[{}].text", i + 1), &b.text);
    }
    found
}

/// Whether there are link devices (hostmode TNCs, FlexNet), whose radio channels are known only
/// while they run.
fn has_links(c: &Config) -> bool {
    let link =
        |d: &Device| device_spec(&d.kind).is_none() && !matches!(d.kind, DeviceKind::Node(_));
    c.devices.iter().any(|d| !d.disabled && link(d))
}

/// What is wrong with the servers for other programs that are switched on.
fn check_programs(c: &Config, ports: &[PortLine], found: &mut Vec<String>) {
    let (kiss, agwpe) = (&c.programs.kiss, &c.programs.agwpe);
    for (name, s) in [("kiss", kiss), ("agwpe", agwpe)].into_iter().filter(|(_, s)| s.on) {
        let port = s.port;
        let connects = |d: &Device| !d.disabled && paxcore::connects_to(&d.kind, port);
        if let Some(i) = c.devices.iter().position(connects) {
            found.push(format!("programs.{name}.port: devices[{}] connects to {port}", i + 1));
        }
        let names =
            |p: &PortLine| p.info.as_ref().is_some_and(|i| i.is_in(std::slice::from_ref(&s.radio)));
        if !s.radio.is_empty() && !ports.iter().any(names) && !has_links(c) {
            found.push(format!("programs.{name}.radio: no port has the name \"{}\"", s.radio));
        }
        if let Some(a) = s.bad_address() {
            let text = "is no IPv4 address or network (192.168.1.0/24)";
            found.push(format!("programs.{name}.allowed: \"{a}\" {text}"));
        }
    }
    if kiss.on && agwpe.on && kiss.port == agwpe.port {
        found.push(format!("programs.agwpe.port: {} is that of programs.kiss", agwpe.port));
    }
}

/// What is wrong with the beacons that are switched on.
fn check_beacons(c: &Config, ports: &[PortLine], found: &mut Vec<String>) {
    let links = has_links(c);
    for (i, b) in c.beacons.iter().enumerate().filter(|(_, b)| b.active) {
        let at = format!("beacons[{}]", i + 1);
        let of_node = b.call.is_empty();
        if of_node && !c.runs_paxnet() {
            found.push(format!("{at}.call: empty, the one of PaxNet, which does not run"));
        } else if !of_node && paxtypes::Callsign::parse(&b.call).is_none() {
            found.push(format!("{at}.call: \"{}\" is no callsign", b.call));
        }
        if ax25::parse_path(&b.destination).is_none() {
            let text = "is no callsign with digipeaters";
            found.push(format!("{at}.destination: \"{}\" {text}", b.destination));
        }
        let names = |p: &PortLine| {
            p.on && p.info.as_ref().is_some_and(|i| i.is_in(std::slice::from_ref(&b.channel)))
        };
        let there = b.channel == config::BeaconSettings::ALL || ports.iter().any(names);
        if !there && (of_node || !links) {
            found.push(format!("{at}.channel: no port has the name \"{}\"", b.channel));
        }
        if b.text.trim().is_empty() {
            found.push(format!("{at}.text: empty"));
        } else if let Err(name) = paxcore::beacon_files(&b.text) {
            found.push(format!("{at}.text: \"{name}\" is no name of a file for beacons"));
        }
    }
}

/// What is wrong with the settings, each in one line.
pub fn check(c: &Config) -> Vec<String> {
    let mut found = Vec::new();
    let ports = ports(c);
    for m in c.my_calls.iter().filter(|m| paxtypes::Callsign::parse(&m.call).is_none()) {
        found.push(format!("my_calls: \"{}\" is no callsign", m.call));
    }
    for (i, d) in c.devices.iter().enumerate().filter(|(_, d)| !d.disabled) {
        let host = match &d.kind {
            DeviceKind::Axudp(a) => &a.host,
            DeviceKind::Axip(a) => &a.host,
            DeviceKind::Ipkiss(i) => &i.host,
            DeviceKind::Direwolf(d) => &d.host,
            DeviceKind::Agwpe(a) => &a.host,
            _ => continue,
        };
        if host.trim().is_empty() {
            found.push(format!("devices[{}].host: empty", i + 1));
        }
    }
    for (i, d) in c.devices.iter().enumerate().filter(|(_, d)| !d.disabled) {
        let DeviceKind::Paxon(p) = &d.kind else { continue };
        match crate::specs::borrowed_access(p) {
            None => {
                let at = format!("devices[{}].access", i + 1);
                found.push(format!("{at}: no access line of another Paxon"));
            }
            Some(a) if a.relay.is_none() && a.address.is_none() => {
                let at = format!("devices[{}].address", i + 1);
                found.push(format!("{at}: empty, and the access line names no relay"));
            }
            Some(_) => {}
        }
        if p.port.trim().is_empty() {
            found.push(format!("devices[{}].port: empty", i + 1));
        }
    }
    for i in (0..c.devices.len()).filter(|&i| c.devices[i].lent && !c.devices[i].is_lent()) {
        found.push(format!("devices[{}].lent: this kind of device cannot be lent", i + 1));
    }
    let mut accesses = Vec::new();
    for (i, d) in c.devices.iter().enumerate().filter(|(_, d)| !d.disabled) {
        let DeviceKind::AxudpUsers(a) = &d.kind else { continue };
        if accesses.contains(&a.local_port) {
            let port = a.local_port;
            found.push(format!("devices[{}].local_port: a second user access on {port}", i + 1));
        }
        accesses.push(a.local_port);
        if !a.login {
            continue;
        }
        for (n, call) in a.bad_lines() {
            found.push(format!(
                "devices[{}].users: line {n} (\"{call}\") is no callsign without SSID with a password of {NODE_MIN_PASSWORD} characters at least; it lets nobody in",
                i + 1
            ));
        }
        if a.registered().next().is_none() {
            found.push(format!("devices[{}].users: nobody can log in", i + 1));
        }
        // (PaxNet alone logs them in, and nothing else gets in before)
        let info = ports.get(i).and_then(|p| p.info.as_ref());
        let works = |n: &NodeSettings| info.is_some_and(|p| !p.is_in(&n.ports_off));
        if !c.running_paxnet().is_some_and(works) {
            let why = "PaxNet, where users log in, does not work on this port; nobody gets in";
            found.push(format!("devices[{}].login: {why}", i + 1));
        }
    }
    check_beacons(c, &ports, &mut found);
    check_programs(c, &ports, &mut found);
    let nodes = c.devices.iter().enumerate().filter(|(_, d)| !d.disabled);
    let mut nodes = nodes.filter_map(|(i, d)| match &d.kind {
        DeviceKind::Node(n) => Some((format!("devices[{}]", i + 1), n)),
        _ => None,
    });
    if let Some((at, node)) = nodes.next() {
        check_node(c, node, &at, &ports, &mut found);
    }
    found.extend(nodes.map(|(at, _)| format!("{at}: a second PaxNet; there can be only one")));
    found
}

fn check_node(
    c: &Config,
    node: &NodeSettings,
    at: &str,
    ports: &[PortLine],
    found: &mut Vec<String>,
) {
    let calls = node.calls();
    let own = |call: &paxtypes::Callsign| {
        let is = |m: &config::MyCall, ssid: &u8| {
            paxtypes::Callsign::parse(&format!("{}-{ssid}", m.call)).as_ref() == Some(call)
        };
        c.my_calls.iter().any(|m| m.ssids.iter().any(|s| is(m, s)))
    };
    if node.call.trim().is_empty() {
        found.push(format!("{at}.call: empty; PaxNet does not work without a callsign"));
    } else if calls.is_empty() {
        let text = "no callsign (without an SSID: ssid_low and ssid_high name them)";
        found.push(format!("{at}.call: \"{}\" is {text}", node.call));
    } else if calls.iter().all(own) {
        found.push(format!("{at}.call: all calls of PaxNet are in my_calls too"));
    }
    if !node.sysop_password.is_empty() && node.sysop().is_none() {
        found.push(format!(
            "{at}.sysop_password: shorter than {NODE_MIN_PASSWORD} characters; nobody gets in as sysop"
        ));
    }
    if node.alias.is_empty() && !node.netrom_ports.is_empty() {
        found.push(format!("{at}.netrom_ports: there is no NET/ROM without an alias"));
    }

    // the ports named by their names
    let there = |name: &str| {
        let name = [name.to_string()];
        ports.iter().any(|p| p.info.as_ref().is_some_and(|i| i.is_in(&name)))
    };
    let of_link = |name: &str| c.devices.iter().any(|d| is_radio_of(&d.kind, name));
    for l in &node.port_numbers {
        let one = NodeSettings { port_numbers: vec![l.clone()], ..NodeSettings::default() };
        match one.numbered_ports().next() {
            None => found.push(format!(
                "{at}.port_numbers: \"{l}\" is no number (up to {NODE_MAX_PORT}) with the name of a port"
            )),
            Some((_, name)) if !there(name) && !of_link(name) => {
                found.push(format!("{at}.port_numbers: no port has the name \"{name}\""));
            }
            _ => {}
        }
    }
    for (list, names) in [
        ("ports_off", &node.ports_off),
        ("closed_ports", &node.closed_ports),
        ("find_ports", &node.find_ports),
        ("netrom_ports", &node.netrom_ports),
        ("dama_ports", &node.dama_ports),
        ("only_ports", &node.only_ports),
    ] {
        for name in names.iter().filter(|n| !there(n)) {
            found.push(format!("{at}.{list}: no port has the name \"{name}\""));
        }
    }

    for name in node.link_ports.iter().filter(|n| !of_link(n)) {
        found.push(format!(
            "{at}.link_ports: no TNC in host mode and no FlexNet has the radio channel \"{name}\""
        ));
    }
    // (which numbers they have without one of the settings only the running device tells)
    let access: Vec<u32> = node.link_ports.iter().filter_map(|n| node.port_number(n)).collect();
    let unnumbered = access.len() < node.link_ports.len();

    // the ports named by their numbers
    let works = |p: &&PortLine| p.info.is_some() && p.on;
    for (i, p) in ports.iter().enumerate().filter(|(_, p)| works(p)) {
        if ports[..i].iter().filter(works).any(|q| q.number == p.number) {
            found.push(format!("{p}: another port has this number; set {at}.port_numbers"));
        }
    }
    if let Some(ssid) = node.mailbox.ssid
        && !(node.ssid_low + 1..=node.ssid_high).contains(&ssid)
    {
        let why = "is none of PaxNet's behind the first";
        found.push(format!("{at}.mailbox.ssid: {ssid} {why}"));
    }
    for l in paxcore::node_lines(node) {
        let Some(named) = l.ports else {
            found.push(format!("{at}.{}: \"{}\" cannot be read and is left out", l.list, l.line));
            continue;
        };
        for n in named {
            let of_number = || ports.iter().filter(|p| p.number == n);
            let frames = || of_number().any(|p| p.info.is_some());
            if access.contains(&n) || unnumbered && !frames() {
                let local = l.line.split_whitespace().any(|w| w.eq_ignore_ascii_case("LOCAL"));
                let neighbour = l.list == "links" && !local || l.list == "search";
                if access.contains(&n) && neighbour {
                    found.push(format!(
                        "{at}.{}: \"{}\": port {n} is for access only",
                        l.list, l.line
                    ));
                }
                continue;
            }
            let why = if of_number()
                .any(|p| works(&p) && !p.info.as_ref().is_some_and(|i| i.is_in(&node.ports_off)))
            {
                continue;
            } else if of_number().any(|p| works(&p)) {
                "is in ports_off"
            } else if of_number().any(|p| p.info.is_some()) {
                "is switched off"
            } else if of_number().next().is_some() {
                "is none PaxNet works on"
            } else {
                "does not exist"
            };
            found.push(format!("{at}.{}: \"{}\": port {n} {why}", l.list, l.line));
        }
    }
}

/// Whether a radio channel of the name `name` can be one of the device `kind`, which has layer 2
/// of its own: how many it has is known only once it runs.
fn is_radio_of(kind: &DeviceKind, name: &str) -> bool {
    match kind {
        DeviceKind::HostmodeSerial(h)
        | DeviceKind::Pactor(config::PactorSettings { modem: h, .. }) => {
            let port = h.port.trim();
            let port =
                devices::tnc::com_number(port).map_or_else(|| port.to_string(), |n| n.to_string());
            let rest = name.strip_prefix("HM").and_then(|n| n.strip_prefix(port.as_str()));
            rest.is_some_and(|r| r.chars().all(|c| c.is_ascii_digit()))
        }
        DeviceKind::Flexnet(_) => name.starts_with("FLEX"),
        _ => false,
    }
}

/// The serial ports of the devices that are switched on, each with the place of its device in
/// the file.
pub fn serial_ports(c: &Config) -> Vec<(String, String)> {
    let ptt_port = |method, civ: bool, port: &str| {
        let serial = matches!(method, config::PttMethod::Rts | config::PttMethod::Dtr);
        (serial || civ).then(|| port.to_string())
    };
    let port = |k: &DeviceKind| match k {
        DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Srp(t) => Some(t.port.clone()),
        DeviceKind::Tnc7multi(t) => Some(t.port.clone()),
        DeviceKind::Pr430(p) => Some(p.port.clone()),
        // (one in the network has none)
        DeviceKind::HostmodeSerial(h)
        | DeviceKind::Pactor(config::PactorSettings { modem: h, .. }) => {
            Some(hostmode_port(h)).filter(|p| devices::tnc::network_address(p).is_none())
        }
        DeviceKind::Soundmodem(s) => ptt_port(s.ptt, s.civ.is_some(), &s.ptt_port),
        DeviceKind::Addon(v) => ptt_port(v.ptt, v.civ.is_some(), &v.ptt_port),
        _ => None,
    };
    let devices = c.devices.iter().enumerate().filter(|(_, d)| !d.disabled);
    devices.filter_map(|(i, d)| Some((format!("devices[{}]", i + 1), port(&d.kind)?))).collect()
}

/// Whether this computer has the serial port now.
pub fn serial_port_there(port: &str) -> bool {
    if cfg!(windows) {
        let all = devices::tnc::list_serial_ports();
        all.iter().any(|p| p.eq_ignore_ascii_case(port.trim()))
    } else {
        Path::new(port.trim()).exists()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(text: &str) -> (Config, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        portable::fs::write(&file, text).unwrap();
        let checked = check_file(&file).unwrap();
        // nothing else is there, and the file is as it was
        assert_eq!(portable::fs::read_dir(dir.path()).unwrap().count(), 1);
        assert_eq!(portable::fs::read_to_string(&file).unwrap(), text);
        checked
    }

    const GOOD: &str = r#"
        version = 1
        [[devices]]
        type = "kiss"
        port = "/dev/ttyUSB0"
        [[devices]]
        type = "axudp"
        host = "db0abc.example"
        name = "DB0ABC"
        [[devices]]
        type = "node"
        call = "DB0XYZ"
        ssid_high = 3
        port_numbers = ["1 KISS:/dev/ttyUSB0:0", "2 AXUDP10093 DB0ABC"]
        find_ports = ["AXUDP10093"]
        links = ["2 DB0ABC"]
        beacons = ["10 * QST :PaxNet"]
        [[devices]]
        type = "flexnet"
        disabled = true
    "#;

    #[test]
    fn a_good_file() {
        let (c, found) = checked(GOOD);
        assert_eq!(found, Vec::<String>::new());
        let shown: Vec<String> = ports(&c).iter().map(|p| p.to_string()).collect();
        let expected = [
            "port 1 (KISS:/dev/ttyUSB0:0)",
            "port 2 (AXUDP10093 DB0ABC)",
            "PaxNet",
            "port 3 (FlexNet)",
        ];
        assert_eq!(shown, expected);
        let line = "DB0XYZ-0 to DB0XYZ-3, neighbours set: 1, no sysop password";
        assert_eq!(paxnet(&c).as_deref(), Some(line));
        assert_eq!(serial_ports(&c), [("devices[1]".to_string(), "/dev/ttyUSB0".to_string())]);
    }

    /// The radio channels of a TNC in host mode: which it has only the running TNC tells.
    #[test]
    fn channels_for_access() {
        let with = |links: &str, access: &str| {
            let text = r#"
                version = 1
                [[devices]]
                type = "hostmode_serial"
                port = "COM3"
                [[devices]]
                type = "node"
                call = "DB0XYZ"
                "#;
            checked(&format!("{text}links = [{links}]\nlink_ports = [{access}]\n{NUMBERS}")).1
        };
        const NUMBERS: &str = "port_numbers = [\"0 HM31\", \"5 HM32\"]\n";
        let none = Vec::<String>::new();
        assert_eq!(with("\"0 DB0BOX-8 LOCAL\"", "\"HM31\", \"HM32\""), none);
        // a number only the TNC knows
        assert_eq!(with("\"7 DB0BOX-8 LOCAL\"", "\"HM33\""), none);
        assert_eq!(
            with("\"5 DB0ABC\"", "\"HM32\", \"FLEX01\""),
            [
                "devices[2].link_ports: no TNC in host mode and no FlexNet has the radio channel \"FLEX01\"",
                "devices[2].links: \"5 DB0ABC\": port 5 is for access only",
            ]
        );
    }

    #[test]
    fn extensions_are_ports() {
        let text = r#"
            version = 1
            [[devices]]
            type = "extension"
            extension = "example"
            input = "USB Audio"
            ptt = "rts"
            ptt_port = "/dev/ttyUSB1"
            [[devices]]
            type = "extension"
            extension = "example"
            input = "USB Audio 2"
            values = { speed = "fast" }
            ptt = "dtr"
            ptt_port = "/dev/ttyUSB2"
        "#;
        let (c, found) = checked(text);
        assert_eq!(found, Vec::<String>::new());
        assert_eq!(ports(&c)[0].to_string(), "port 0 (example USB Audio)");
        assert_eq!(ports(&c)[1].to_string(), "port 1 (example USB Audio 2)");
        let serial = serial_ports(&c);
        let serial: Vec<&str> = serial.iter().map(|(_, port)| port.as_str()).collect();
        assert_eq!(serial, ["/dev/ttyUSB1", "/dev/ttyUSB2"]);
    }

    #[test]
    fn what_is_wrong_is_named() {
        let text = GOOD
            .replace("links = [", "sysop_pasword = 1\nsysop_password = \"short\"\nlinks = [\"nonsense\", \"7 DB0DEF\", \"3 DB0GHI\", ")
            .replace("find_ports = [", "netrom_ports = [\"KISS:COM1:0\"]\nfind_ports = [")
            .replace("\"2 AXUDP10093 DB0ABC\"", "\"1 AXUDP10093 DB0ABC\", \"x\"")
            .replace("host = \"db0abc.example\"", "host = \"\"\nlocal_port = \"x\"");
        let (_, found) = checked(&text);
        let expected = [
            "devices[2].local_port: ",
            "devices[3].sysop_pasword: no setting of this name",
            "devices[2].host: empty",
            "devices[3].sysop_password: shorter than 20 characters",
            "devices[3].netrom_ports: there is no NET/ROM without an alias",
            "devices[3].port_numbers: \"x\" is no number",
            "devices[3].netrom_ports: no port has the name \"KISS:COM1:0\"",
            "port 1 (AXUDP10093 DB0ABC): another port has this number",
            "devices[3].links: \"nonsense\" cannot be read",
            "devices[3].links: \"7 DB0DEF\": port 7 does not exist",
            "devices[3].links: \"3 DB0GHI\": port 3 is none PaxNet works on",
            "devices[3].links: \"2 DB0ABC\": port 2 is none PaxNet works on",
        ];
        assert_eq!(found.len(), expected.len(), "{found:#?}");
        for (f, e) in found.iter().zip(expected) {
            assert!(f.starts_with(e), "{f}\n{e}");
        }
    }

    #[test]
    fn one_user_access_on_a_udp_port() {
        let access = |port| format!("[[devices]]\ntype = \"axudp_users\"\nlocal_port = {port}\n");
        let (c, found) = checked(&format!("{GOOD}\n{}{}", access(10093), access(10094)));
        assert_eq!(found, Vec::<String>::new());
        let names: Vec<String> = ports(&c).iter().map(|p| p.name.clone()).collect();
        assert!(names.contains(&"AXUDP10093 users".to_string()), "{names:?}");
        let (c, found) = checked(&format!("{GOOD}\n{}{}", access(10093), access(10093)));
        let second = format!("devices[{}].local_port: a second user access", c.devices.len());
        assert!(found[0].starts_with(&second), "{found:?}");
    }

    /// Who may log in at the user access; a line nobody can read is named without its password.
    #[test]
    fn the_login_of_the_user_access() {
        let access = |users: &str| {
            format!("[[devices]]\ntype = \"axudp_users\"\nlogin = true\nusers = [{users}]\n")
        };
        let good = access("\"DL1ABC 0123456789abcdefghij\"");
        let (c, found) = checked(&format!("{GOOD}\n{good}"));
        assert_eq!(found, Vec::<String>::new());
        let at = format!("devices[{}]", c.devices.len());
        let (_, found) = checked(&format!("{GOOD}\n{}", access("\"DL1ABC-1 short\"")));
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with(&format!("{at}.users: line 1 (\"DL1ABC-1\")")), "{found:?}");
        assert!(!found[0].contains("short"), "{found:?}");
        assert_eq!(found[1], format!("{at}.users: nobody can log in"));
        let (_, found) = checked(&good);
        assert!(found.iter().any(|f| f.starts_with("devices[1].login: PaxNet")), "{found:?}");
    }

    #[test]
    fn ports_lent_and_borrowed() {
        let access =
            "paxon://connect?name=a&key=abcdeabcdeabcdeabcdeabcde&address=ws%3A%2F%2Fa%3A1%2F";
        let good = format!("{GOOD}\n[experiments]\nlend_ports = true\n");
        let borrowed = |access: &str, port: &str| {
            format!(
                "{good}\n[[devices]]\ntype = \"paxon\"\naccess = \"{access}\"\nport = \"{port}\"\n"
            )
        };
        let (c, found) = checked(&borrowed(access, "KISS:COM3:0"));
        assert_eq!(found, Vec::<String>::new());
        assert_eq!(ports(&c).last().unwrap().name, "PAXON:a:1/KISS:COM3:0");
        let (_, found) = checked(&borrowed("x", ""));
        assert_eq!(found.len(), 2, "{found:?}");
        // (a line made without a relay)
        let (line, _) = access.split_once("&address").unwrap();
        let (_, found) = checked(&borrowed(line, "KISS:COM3:0"));
        assert!(found[0].contains("address: empty") && found.len() == 1, "{found:?}");
        let with = format!("{line}\"\naddress = \"Shack:7041");
        let (c, found) = checked(&borrowed(&with, "KISS:COM3:0"));
        assert_eq!(found, Vec::<String>::new());
        assert_eq!(ports(&c).last().unwrap().name, "PAXON:shack:7041/KISS:COM3:0");
        let lent =
            |kind: &str| {
                checked(&good.replace(
                    &format!("type = \"{kind}\""),
                    &format!("type = \"{kind}\"\nlent = true"),
                ))
                .1
            };
        assert_eq!(lent("kiss"), Vec::<String>::new());
        assert_eq!(lent("flexnet").len(), 1);
        // without the experiment there is neither
        let (c, found) = checked(&borrowed(access, "KISS:COM3:0").replace(&good, GOOD));
        assert!(found.len() == 1 && found[0].ends_with("lend_ports = true in [experiments]"));
        assert!(!c.devices.iter().any(|d| matches!(d.kind, DeviceKind::Paxon(_))));
    }

    #[test]
    fn a_tnc_on_the_network() {
        let (host, name) = ("host = \"10.0.0.7\"", "IPKISS:10.0.0.7");
        let text = GOOD
            .replace("type = \"kiss\"", "type = \"ipkiss\"")
            .replace("port = \"/dev/ttyUSB0\"", host)
            .replace("KISS:/dev/ttyUSB0:0", name);
        let (c, found) = checked(&text);
        assert_eq!(found, Vec::<String>::new());
        assert_eq!(ports(&c)[0].to_string(), format!("port 1 ({name})"));
        let (_, found) = checked(&text.replace(host, ""));
        assert_eq!(found[0], "devices[1].host: empty");
    }

    #[test]
    fn the_call_of_the_node() {
        let with = |call: &str| checked(&GOOD.replace("DB0XYZ", call)).1.join("\n");
        assert!(with("").contains("does not work without a callsign"));
        assert!(with("DB0XYZ-1").contains("is no callsign (without an SSID"));
    }

    #[test]
    fn a_file_that_is_no_settings_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        assert!(check_file(&file).is_err());
        portable::fs::write(&file, "[[devices]\n").unwrap();
        assert!(check_file(&file).unwrap_err().contains("line 1"));
        assert_eq!(portable::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    /// A file a beacon quotes is looked for beside the settings.
    #[test]
    fn files_of_beacons() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let text = "version = 1\n[[devices]]\ntype = \"node\"\ncall = \"DB0XYZ\"\n\
                    beacons = [\"10 * QST :%T %(wx.txt)\", \"10 * QST :%(../x)\"]\n";
        portable::fs::write(&file, text).unwrap();
        let found = || check_file(&file).unwrap().1;
        assert_eq!(found().len(), 2, "{:?}", found());
        assert!(found()[0].contains("cannot be read") && found()[1].contains("wx.txt"));
        portable::fs::create_dir(dir.path().join("Beacons")).unwrap();
        portable::fs::write(crate::beacons::path(dir.path(), "wx.txt"), "7 °C\n").unwrap();
        assert_eq!(found().len(), 1, "{:?}", found());
        let quotes = |file: &str| {
            format!("version = 1\n[[beacons]]\ncall = \"DG1FAZ\"\ntext = \"%({file})\"\n")
        };
        for (file, wrong) in [("wx.txt", 0), ("none", 1), ("../x", 1)] {
            portable::fs::write(dir.path().join("paxon.toml"), quotes(file)).unwrap();
            assert_eq!(found().len(), wrong, "{file}: {:?}", found());
        }
    }

    #[test]
    fn beacons() {
        let of = |beacon: &str| {
            let text = format!("{GOOD}\n[[beacons]]\ntext = \"x\"\n{beacon}\n");
            checked(&text).1
        };
        for good in [
            "",
            "call = \"DG1FAZ-1\"\nchannel = \"AXUDP10093\"",
            "channel = \"AXUDP10093 DB0ABC\"\ndestination = \"QST DB0ABC\"",
            "active = false\ncall = \"?\"",
        ] {
            assert!(of(good).is_empty(), "{good}: {:?}", of(good));
        }
        for wrong in ["call = \"DG1FAZ-77\"", "channel = \"KISSCOM9\"", "destination = \"\""] {
            assert_eq!(of(wrong).len(), 1, "{wrong}: {:?}", of(wrong));
        }
        let alone = "version = 1\n[[beacons]]\ntext = \"\"\nminute = 5\n";
        let found = checked(alone).1;
        assert_eq!(found.len(), 3, "{found:?}");
    }
}
