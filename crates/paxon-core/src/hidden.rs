//! Devices of a kind that a window does not know (added after the protocol version,
//! [`paxcore::knows::device`]), kept from it (K-1). Such a window leaves a device of an
//! unknown kind out as it reads the settings, and would give them back without it: the device
//! would be gone. So the core tells it the settings without these devices and puts them back
//! into what comes from it; the devices run on meanwhile, whatever that window changes.
//!
//! The settings of a KISS TNC that such a window does not know ([`KISS_SETTINGS`]) it is told
//! and passes over; the core puts them back as well ([`device_settings_back`]), and so the CI-V
//! interface of a soundmodem ([`CIV_PTT`]), its channels of the sound card ([`SOUND_CHANNELS`]),
//! the levels of its tones ([`SOUND_EMPHASIS`]), its modes of Robust Packet ([`ROBUST_PACKET`]), the login of the
//! users of the access over AXUDP ([`USER_LOGIN`]), the filter of the monitor ([`MONITOR_FILTER`]), the greeting without a window
//! ([`AWAY_GREETING`]), the numbers of the ports of PaxNet with those for it alone
//! ([`NODE_PORTS`]), the partners of its convers ([`NODE_CONVERS`]), its own commands
//! ([`NODE_COMMANDS`]), the TNCs it works on ([`NODE_LINK_PORTS`]) and its mailbox
//! ([`NODE_MAILBOX`]), the names of the devices ([`DEVICE_NAMES`]), whether one is lent and the
//! experiments ([`LENDING`]), the servers for other programs ([`Event::ProgramServers`]) and the radio memories
//! ([`Event::RadioState`]).
//!
//! The passwords of Winlink are kept from a window that does not know them
//! ([`WINLINK_PASSWORDS`]): it could not read the stations with one. What it changes leaves them
//! ([`paxcore::Station::complete_older`]).

use config::{
    AxudpUsersSettings, BeaconSettings, Config, Device, DeviceKind, KissChecksum, NodeSettings,
    PttMethod, SoundmodemSettings,
};
use paxcore::knows::{
    AWAY_GREETING, CIV_PTT, DEVICE_NAMES, KISS_ACK, KISS_SETTINGS, Knows, LENDING, MONITOR_FILTER,
    NODE_COMMANDS, NODE_CONVERS, NODE_LINK_PORTS, NODE_MAILBOX, NODE_PORTS, ROBUST_PACKET,
    SOUND_CHANNELS, SOUND_EMPHASIS, USER_LOGIN, WINLINK_PASSWORDS, device_known_by,
};
use paxcore::{Event, PortId, Settings};

/// The event by which a client knows the servers for other programs and their settings.
const PROGRAMS: &str = "ProgramServers";

/// The event by which a client knows how transceivers are tuned, and the radio memories.
const RADIO: &str = "RadioState";

/// The port of each device in the order of the settings ([`paxcore::Command::DeviceNumbers`]);
/// None: numbered by their place.
type Numbers = Option<Vec<Option<PortId>>>;

fn read(settings: &str) -> Option<Config> {
    Config::from_toml_tolerant(settings).ok().map(|l| l.value)
}

/// Whether a client that knows `knows` knows every kind of device: nothing is kept from it.
pub fn knows_all(knows: &Knows) -> bool {
    paxcore::knows::DEVICES.iter().all(|d| knows.contains(*d))
}

/// The settings `text` with those of their devices that a client that knows `knows` does not
/// know, by their place; None: it knows them all.
fn hidden(text: &str, knows: &Knows) -> Option<(Config, Vec<usize>)> {
    if knows_all(knows) {
        return None;
    }
    let c = read(text)?;
    let places: Vec<usize> =
        (0..c.devices.len()).filter(|&i| !device_known_by(&c.devices[i].kind, knows)).collect();
    (!places.is_empty()).then_some((c, places))
}

/// The numbers of `count` devices, written out.
fn written_out(numbers: Option<&[Option<PortId>]>, count: usize) -> Vec<Option<PortId>> {
    match numbers {
        Some(n) => (0..count).map(|i| n.get(i).copied().flatten()).collect(),
        None => (0..count).map(|i| Some(PortId(i as u32))).collect(),
    }
}

/// The settings `text` as a client that knows `knows` is told them.
pub fn shown(text: &str, knows: &Knows) -> String {
    let Some((mut c, places)) = hidden(text, knows) else { return text.to_string() };
    for i in places.into_iter().rev() {
        c.devices.remove(i);
    }
    c.settings_toml().unwrap_or_else(|_| text.to_string())
}

/// The event `e` as a client that knows `knows` is told it: settings without the devices it
/// does not know. Their ports come after those of the others, where no device of the client
/// belongs to them: it counts them as taken when it numbers a new device. Stations without the
/// passwords it does not know.
pub fn for_client(mut e: Event, knows: &Knows) -> Event {
    if !knows.contains(WINLINK_PASSWORDS) {
        let stations = match &mut e {
            Event::Stations { stations } => stations.as_mut_slice(),
            Event::Station { station: Some(s), .. }
            | Event::StationRefused { station: Some(s), .. } => std::slice::from_mut(s),
            _ => &mut [],
        };
        for s in stations {
            s.take_winlink_passwords();
        }
    }
    if let Event::CoreSettings { settings, device_numbers, .. }
    | Event::CoreSettingsChanged { settings, device_numbers }
    | Event::CoreSettingsRefused { settings, device_numbers, .. } = &mut e
        && let Some((c, places)) = hidden(settings, knows)
    {
        let numbers = written_out(device_numbers.as_deref(), c.devices.len());
        let (theirs, others): (Vec<_>, Vec<_>) =
            numbers.into_iter().enumerate().partition(|(i, _)| !places.contains(i));
        let others = others.into_iter().filter(|(_, port)| port.is_some());
        *device_numbers = Some(theirs.into_iter().chain(others).map(|(_, port)| port).collect());
        *settings = shown(settings, knows);
    }
    e
}

/// Whether a client that knows `knows` knows all settings of the devices it was told.
pub fn device_settings_known(knows: &Knows) -> bool {
    let node = [NODE_PORTS, NODE_CONVERS, NODE_COMMANDS, NODE_LINK_PORTS, NODE_MAILBOX];
    let sound = [CIV_PTT, SOUND_CHANNELS, SOUND_EMPHASIS, ROBUST_PACKET];
    let others = [KISS_SETTINGS, KISS_ACK, DEVICE_NAMES, USER_LOGIN];
    others.iter().chain(&sound).chain(&node).all(|k| knows.contains(*k))
}

/// Gives `device` of a client that knows `knows` the settings that client does not know, from
/// the settings `now`: [`kiss_settings_back`], those of PaxNet, of the user access and of a
/// soundmodem, its name
/// (`name_back`). Whether there were any. `used` are the places of the soundmodems of `now` that others have already taken theirs
/// from; that of this one is added.
pub fn device_settings_back(
    now: &Config,
    device: &mut DeviceKind,
    used: &mut Vec<usize>,
    knows: &Knows,
) -> bool {
    // (the name last: a soundmodem is found by the number it gets back)
    let settings = kind_settings_back(now, device, used, knows);
    name_back(now, device, knows) || settings
}

/// The devices of `now` that `device` most likely was: of its kind, at the same place.
fn same_devices<'a>(now: &'a Config, device: &DeviceKind) -> impl Iterator<Item = &'a Device> {
    let kind_of = std::mem::discriminant::<DeviceKind>;
    let (kind, id) = (kind_of(device), device.device_id());
    let same = move |k: &DeviceKind| kind_of(k) == kind && k.device_id().eq_ignore_ascii_case(&id);
    now.devices.iter().filter(move |d| same(&d.kind))
}

/// Gives `device` the name of the same device in the settings `now`, if the client does not know
/// names: it knows only those of AXUDP and AXIP devices.
fn name_back(now: &Config, device: &mut DeviceKind, knows: &Knows) -> bool {
    if knows.contains(DEVICE_NAMES)
        || matches!(device, DeviceKind::Axudp(_) | DeviceKind::Axip(_))
        || device.name() != Some("")
    {
        return false;
    }
    let same = same_devices(now, device).map(|d| &d.kind);
    let Some(name) = same.filter_map(DeviceKind::name).find(|n| !n.is_empty()) else {
        return false;
    };
    let name = name.to_string();
    device.name_mut().map(|n| *n = name).is_some()
}

/// The settings of its kind for [`device_settings_back`].
fn kind_settings_back(
    now: &Config,
    device: &mut DeviceKind,
    used: &mut Vec<usize>,
    knows: &Knows,
) -> bool {
    if let DeviceKind::Node(n) = device {
        return node_settings_back(now, n, knows);
    }
    if let DeviceKind::AxudpUsers(a) = device {
        return !knows.contains(USER_LOGIN) && login_back(now, a);
    }
    let DeviceKind::Soundmodem(s) = device else { return kiss_settings_back(now, device, knows) };
    let Some((place, same)) = same_soundmodem(now, s, used) else { return false };
    used.push(place);
    let before = s.clone();
    // a client that does not know CI-V has shown "no PTT"; another PTT was chosen on purpose
    if !knows.contains(CIV_PTT) && s.civ.is_none() && s.ptt == PttMethod::None {
        s.civ = same.civ.clone();
    }
    if !knows.contains(SOUND_CHANNELS) {
        s.input_channel = same.input_channel;
        s.output_channel = same.output_channel;
        s.number = same.number;
    }
    if !knows.contains(SOUND_EMPHASIS) {
        s.emphasis = same.emphasis;
    }
    // a client that does not know Robust Packet has shown 1200 baud; another mode was chosen on
    // purpose
    let shown = config::SoundmodemSettings::default().baudrate;
    if !knows.contains(ROBUST_PACKET) && s.baudrate == shown && config::is_robust(same.baudrate) {
        s.baudrate = same.baudrate;
    }
    *s != before
}

/// Gives the user access its login, from the one on the same UDP port; with another port from the
/// only one there is, or everybody would get in.
fn login_back(now: &Config, access: &mut AxudpUsersSettings) -> bool {
    let all = || {
        now.devices.iter().filter_map(|d| match &d.kind {
            DeviceKind::AxudpUsers(a) => Some(a),
            _ => None,
        })
    };
    let only = || all().next().filter(|_| all().count() == 1);
    let same = all().find(|a| a.local_port == access.local_port).or_else(only);
    let Some(a) = same else { return false };
    let before = access.clone();
    access.login = a.login;
    access.users = a.users.clone();
    *access != before
}

/// Gives PaxNet the numbers of its ports, the ports for it alone, the partners of its convers,
/// its own commands, the radio channels of TNCs it works on and its mailbox (one node per core).
fn node_settings_back(now: &Config, node: &mut NodeSettings, knows: &Knows) -> bool {
    let same = now.devices.iter().find_map(|d| match &d.kind {
        DeviceKind::Node(o) => Some(o),
        _ => None,
    });
    let Some(o) = same else { return false };
    let before = node.clone();
    if !knows.contains(NODE_PORTS) {
        node.port_numbers = o.port_numbers.clone();
        node.only_ports = o.only_ports.clone();
    }
    if !knows.contains(NODE_CONVERS) {
        node.convers = o.convers.clone();
    }
    if !knows.contains(NODE_COMMANDS) {
        node.commands = o.commands.clone();
    }
    if !knows.contains(NODE_LINK_PORTS) {
        node.link_ports = o.link_ports.clone();
    }
    if !knows.contains(NODE_MAILBOX) {
        node.mailbox = o.mailbox.clone();
    }
    *node != before
}

/// The soundmodem of `now` that `s` most likely was, with its place: on the same sound cards,
/// and of several the one with the most in common.
fn same_soundmodem<'a>(
    now: &'a Config,
    s: &SoundmodemSettings,
    used: &[usize],
) -> Option<(usize, &'a SoundmodemSettings)> {
    let common = |o: &SoundmodemSettings| {
        let ptt = [o.ptt == s.ptt, o.ptt_port == s.ptt_port, o.gpio == s.gpio];
        let rest = [o.baudrate == s.baudrate, o.fec == s.fec, o.level == s.level];
        ptt.into_iter().chain(rest).filter(|&same| same).count()
    };
    let modems = now.devices.iter().enumerate().filter_map(|(i, d)| match &d.kind {
        DeviceKind::Soundmodem(o) if (&o.input, &o.output) == (&s.input, &s.output) => Some((i, o)),
        _ => None,
    });
    // (the first of equal ones)
    modems.filter(|(i, _)| !used.contains(i)).rev().max_by_key(|(_, o)| common(o))
}

/// Gives the KISS TNC `device` of a client that knows `knows` the settings that client does not
/// know, from the TNC on the same serial port with the same KISS port in the settings `now`.
/// Whether there were any.
pub fn kiss_settings_back(now: &Config, device: &mut DeviceKind, knows: &Knows) -> bool {
    let DeviceKind::Kiss(t) = device else { return false };
    // (one that has them comes from a client that knows them all the same)
    let plain = t.kiss_checksum == KissChecksum::None
        && t.kiss_init.is_empty()
        && !t.kiss_leave
        && t.kiss_exit.is_empty();
    let settings = !knows.contains(KISS_SETTINGS) && plain;
    let ack = !knows.contains(KISS_ACK) && !t.kiss_ack;
    if !settings && !ack {
        return false;
    }
    let same = now.devices.iter().find_map(|d| match &d.kind {
        DeviceKind::Kiss(o)
            if o.port.eq_ignore_ascii_case(&t.port) && o.kiss_port == t.kiss_port =>
        {
            Some(o)
        }
        _ => None,
    });
    let Some(o) = same else { return false };
    let before = t.clone();
    if settings {
        t.kiss_checksum = o.kiss_checksum;
        t.kiss_init = o.kiss_init.clone();
        t.kiss_leave = o.kiss_leave;
        t.kiss_exit = o.kiss_exit.clone();
    }
    // (a checksum chosen there stays)
    if ack && t.kiss_checksum.is_none() {
        t.kiss_ack = o.kiss_ack;
    }
    *t != before
}

/// Gives the settings `theirs` for the core of a client that knows `knows` the filter of the
/// monitor from the settings `now`, if that client does not know it.
pub fn filter_back(now: &str, theirs: &mut Settings, knows: &Knows) {
    if !knows.contains(MONITOR_FILTER)
        && let Some(now) = read(now)
    {
        theirs.monitor_calls = now.monitor.filter_calls;
        theirs.monitor_radio = now.monitor.filter_port;
    }
}

/// The settings `theirs` of a client that knows `knows`, with what it does not know of the
/// settings `now`: the devices that it was not told, at their places, and settings of the
/// others.
pub fn settings_back(now: &str, theirs: String, knows: &Knows) -> String {
    let theirs = devices_back(now, theirs, knows);
    if device_settings_known(knows)
        && [MONITOR_FILTER, AWAY_GREETING, PROGRAMS, LENDING, RADIO]
            .iter()
            .all(|k| knows.contains(*k))
    {
        return theirs;
    }
    let (Some(now), Some(mut c)) = (read(now), read(&theirs)) else { return theirs };
    let mut any = false;
    if !knows.contains(MONITOR_FILTER) {
        let (n, m) = (now.monitor.clone(), &mut c.monitor);
        any = (&n.filter_calls, &n.filter_port) != (&m.filter_calls, &m.filter_port);
        (m.filter_calls, m.filter_port) = (n.filter_calls, n.filter_port);
    }
    if !knows.contains(AWAY_GREETING) {
        any |= c.texts.away_greeting != now.texts.away_greeting;
        c.texts.away_greeting = now.texts.away_greeting.clone();
    }
    if !knows.contains(PROGRAMS) {
        any |= c.programs != now.programs;
        c.programs = now.programs.clone();
    }
    if !knows.contains(RADIO) {
        any |= c.radio_memories != now.radio_memories;
        c.radio_memories = now.radio_memories.clone();
    }
    if !knows.contains(LENDING) {
        any |= c.experiments != now.experiments;
        c.experiments = now.experiments.clone();
    }
    let mut used = Vec::new();
    for d in &mut c.devices {
        any |= device_settings_back(&now, &mut d.kind, &mut used, knows);
        if !knows.contains(LENDING) && !d.lent && same_devices(&now, &d.kind).any(|o| o.lent) {
            (d.lent, any) = (true, true);
        }
    }
    if any { c.settings_toml().unwrap_or(theirs) } else { theirs }
}

/// The beacons written as lines of PaxNet in the settings `c`.
pub fn beacon_lines(c: &Config) -> &[String] {
    let node = c.devices.iter().find_map(|d| match &d.kind {
        DeviceKind::Node(n) => Some(&n.beacons[..]),
        _ => None,
    });
    node.unwrap_or_default()
}

/// The settings `theirs` of a client with the beacons of the settings `now`: it changes them with
/// commands ([`paxcore::Command::PutBeacon`]), and one of before does not know them. Such a
/// one writes those of PaxNet as lines; the new ones go to `new`.
pub fn beacons_back(now: &str, theirs: String, new: &mut Vec<BeaconSettings>) -> String {
    let (Some(now), Some(mut c)) = (read(now), read(&theirs)) else { return theirs };
    let lines = beacon_lines(&now);
    if c.beacons == now.beacons && beacon_lines(&c) == lines {
        return theirs;
    }
    let mut kept = lines.to_vec();
    for l in beacon_lines(&c).iter().filter(|l| !lines.contains(l)) {
        match paxon_engine::beacons::of_line(&c, l) {
            Some(b) if now.beacons.contains(&b) => {}
            Some(b) => new.push(b),
            None => kept.push(l.clone()),
        }
    }
    for d in &mut c.devices {
        if let DeviceKind::Node(n) = &mut d.kind {
            n.beacons = std::mem::take(&mut kept);
        }
    }
    c.beacons = now.beacons;
    c.settings_toml().unwrap_or(theirs)
}

fn devices_back(now: &str, theirs: String, knows: &Knows) -> String {
    let Some((now, places)) = hidden(now, knows) else { return theirs };
    let Some(mut c) = read(&theirs) else { return theirs };
    for i in places {
        c.devices.insert(i.min(c.devices.len()), now.devices[i].clone());
    }
    // (a port of another Paxon is read only with its experiment)
    if !knows.contains(LENDING) {
        c.experiments = now.experiments;
    }
    c.settings_toml().unwrap_or(theirs)
}

/// The ports `theirs` of the devices of a client that knows `knows`, with those of the
/// devices of the settings `now` that it was not told (`numbers`: the ports now), at the
/// places [`settings_back`] gives these.
pub fn numbers_back(
    now: &str,
    numbers: &Numbers,
    mut theirs: Vec<Option<PortId>>,
    knows: &Knows,
) -> Vec<Option<PortId>> {
    if let Some((c, places)) = hidden(now, knows) {
        let numbers = written_out(numbers.as_deref(), c.devices.len());
        for i in places {
            theirs.insert(i.min(theirs.len()), numbers[i]);
        }
    }
    theirs
}

/// The port of the UI frames if it is that of a device that a client that knows `knows` was
/// not told: the client finds none for it.
pub fn ui_port(now: &str, numbers: &Numbers, knows: &Knows) -> Option<PortId> {
    let (c, places) = hidden(now, knows)?;
    let i = paxon_engine::setup::ui_port(&c)?.0 as usize;
    if !places.contains(&i) {
        return None;
    }
    written_out(numbers.as_deref(), c.devices.len())[i]
}

#[cfg(test)]
mod tests {
    use super::*;
    use config::{AgwpeSettings, AxudpSettings, Device, DeviceKind};
    use paxcore::RequestId;

    fn axudp(host: &str) -> Device {
        let a = AxudpSettings { host: host.into(), ..AxudpSettings::default() };
        Device::new(DeviceKind::Axudp(a))
    }

    fn agwpe() -> Device {
        let a = AgwpeSettings { host: "agw".into(), radio_port: 2, ..AgwpeSettings::default() };
        Device::new(DeviceKind::Agwpe(a))
    }

    fn text(devices: Vec<Device>) -> String {
        Config { devices, ..Config::default() }.settings_toml().unwrap()
    }

    fn ports(numbers: &[u32]) -> Vec<Option<PortId>> {
        numbers.iter().map(|&n| Some(PortId(n))).collect()
    }

    fn told(settings: &str, device_numbers: Numbers, knows: &Knows) -> (String, Numbers) {
        let e = Event::CoreSettings {
            request: RequestId(1),
            settings: settings.into(),
            device_numbers,
            folders: None,
        };
        match for_client(e, knows) {
            Event::CoreSettings { settings, device_numbers, .. } => (settings, device_numbers),
            e => panic!("{e:?}"),
        }
    }

    /// A window that does not know the passwords of Winlink is told the stations without them.
    #[test]
    fn an_older_window_is_not_told_of_winlink_passwords() {
        use stationdb::{PasswordKey, PasswordKind, PasswordMethod};
        let mut without = paxcore::Station::new("OE9XFR");
        without.set_password(PasswordKey::new("A", PasswordKind::User, PasswordMethod::Md5), "a");
        let mut with = without.clone();
        with.set_password(PasswordKey::new("A", PasswordKind::User, PasswordMethod::Winlink), "b");
        let request = RequestId(1);
        let events = |s: &paxcore::Station| {
            let station = Some(s.clone());
            [
                Event::Stations { stations: vec![s.clone()] },
                Event::Station { call: s.call.clone(), station: station.clone() },
                Event::StationRefused { request, call: s.call.clone(), station },
            ]
        };
        let knows: Knows = [WINLINK_PASSWORDS.to_string()].into();
        for (with, without) in events(&with).into_iter().zip(events(&without)) {
            assert_eq!(for_client(with.clone(), &knows), with);
            assert_eq!(for_client(with, &Knows::new()), without);
        }
    }

    /// A window that knows every kind, and one without a device it does not know, are told the
    /// settings and give them back as they are.
    #[test]
    fn nothing_changes_for_who_knows_the_devices() {
        let all: Knows = paxcore::knows::knows(paxcore::knows::DEVICES).into_iter().collect();
        let none = Knows::new();
        for (devices, knows) in [(vec![axudp("a"), agwpe()], &all), (vec![axudp("a")], &none)] {
            let now = text(devices);
            assert_eq!(told(&now, None, knows), (now.clone(), None));
            assert_eq!(settings_back(&now, "x = 1".into(), knows), "x = 1");
            assert_eq!(numbers_back(&now, &None, ports(&[4]), knows), ports(&[4]));
            assert_eq!(ui_port(&now, &None, knows), None);
        }
    }

    /// An older window is told the other devices with their ports, and that the port of the
    /// one it does not know is taken; what it changes does not touch that one.
    #[test]
    fn an_older_window_does_not_delete_what_it_does_not_know() {
        let old = Knows::new();
        let now = text(vec![axudp("a"), agwpe(), axudp("b")]);
        let (shown, numbers) = told(&now, None, &old);
        assert_eq!(shown, text(vec![axudp("a"), axudp("b")]));
        assert_eq!(numbers, Some(ports(&[0, 2, 1])));
        let (_, numbers) = told(&now, Some(ports(&[7, 9, 8])), &old);
        assert_eq!(numbers, Some(ports(&[7, 8, 9])));
        // given back unchanged, with one more, with one and with none left
        let cases = [
            (vec![axudp("a"), axudp("b")], vec![axudp("a"), agwpe(), axudp("b")]),
            (
                vec![axudp("a"), axudp("b"), axudp("c")],
                vec![axudp("a"), agwpe(), axudp("b"), axudp("c")],
            ),
            (vec![axudp("b")], vec![axudp("b"), agwpe()]),
            (vec![], vec![agwpe()]),
        ];
        for (theirs, all) in cases {
            assert_eq!(settings_back(&now, text(theirs), &old), text(all));
        }
        // the ports at the same places
        for (theirs, all) in [
            (&[7, 8][..], &[7, 9, 8][..]),
            (&[7, 8, 10], &[7, 9, 8, 10]),
            (&[8], &[8, 9]),
            (&[], &[9]),
        ] {
            let numbers = Some(ports(&[7, 9, 8]));
            assert_eq!(numbers_back(&now, &numbers, ports(theirs), &old), ports(all));
        }
    }

    /// A window that knows PaxNet, but not the numbers of its ports: they stay, for the file
    /// and for the node that takes its settings.
    #[test]
    fn an_older_window_does_not_clear_the_numbers_of_the_ports() {
        let node = |call: &str, new: bool, later: bool| {
            let mut n = config::NodeSettings { call: call.into(), ..Default::default() };
            if new {
                n.port_numbers = vec!["3 KISSCOM3".into()];
                n.only_ports = vec!["KISSCOM3".into()];
            }
            if later {
                n.convers = vec!["DB0CCC".into()];
                n.commands = vec!["DX DB0CCC-6".into()];
                n.link_ports = vec!["HM31".into()];
                n.mailbox.boards = vec!["NEWS 0 S News".into()];
            }
            Device::new(DeviceKind::Node(n))
        };
        let now = text(vec![axudp("a"), node("DB0AAA", true, true)]);
        let mut knows: Knows = [paxcore::knows::DEVICES[1].to_string()].into();
        let theirs = text(vec![axudp("a"), node("DB0BBB", false, false)]);
        let kept = text(vec![axudp("a"), node("DB0BBB", true, true)]);
        assert_eq!(settings_back(&now, theirs.clone(), &knows), kept);
        let mut device = node("DB0BBB", false, false).kind;
        assert!(device_settings_back(&read(&now).unwrap(), &mut device, &mut vec![], &knows));
        assert_eq!(device, node("DB0BBB", true, true).kind);
        // one that knows them can clear them
        knows.insert(NODE_PORTS.into());
        let kept = text(vec![axudp("a"), node("DB0BBB", false, true)]);
        assert_eq!(settings_back(&now, theirs.clone(), &knows), kept);
        knows
            .extend([NODE_CONVERS, NODE_COMMANDS, NODE_LINK_PORTS, NODE_MAILBOX].map(String::from));
        assert_eq!(settings_back(&now, theirs.clone(), &knows), theirs);
    }

    /// The beacons stay whatever a window writes; a line of PaxNet a window of before adds is a
    /// new one.
    #[test]
    fn no_window_changes_the_beacons_with_the_settings() {
        let settings = |beacons: &[BeaconSettings], lines: &[&str], channels| {
            let beacons = beacons.to_vec();
            let lines = lines.iter().map(|l| l.to_string()).collect();
            let node = NodeSettings { call: "DB0AAA".into(), beacons: lines, ..Default::default() };
            let devices = vec![Device::new(DeviceKind::Node(node))];
            let mut c = Config { beacons, devices, ..Config::default() };
            c.general.channels = channels;
            c.settings_toml().unwrap()
        };
        let beacon = |text: &str| BeaconSettings {
            destination: "QST".into(),
            text: text.into(),
            minutes: 10,
            ..Default::default()
        };
        let there = [beacon("a")];
        let now = settings(&there, &[], 8);
        let back = |theirs: String| {
            let mut new = Vec::new();
            (beacons_back(&now, theirs, &mut new), new)
        };
        let same = settings(&there, &[], 9);
        assert_eq!(back(same.clone()), (same.clone(), vec![]));
        assert_eq!(back(settings(&[], &[], 9)), (same.clone(), vec![]));
        let lines = ["10 * QST :a", "10 * QST :b"];
        assert_eq!(back(settings(&[], &lines, 9)), (same, vec![beacon("b")]));
        assert_eq!(back(settings(&[], &["x"], 9)), (settings(&there, &["x"], 9), vec![]));
    }

    /// An older window changes the TX delay of a KISS TNC: what it does not know of it stays,
    /// for the file and for the port that starts again. A window that knows it can clear it.
    #[test]
    fn an_older_window_does_not_clear_the_kiss_settings() {
        let kiss = |port: &str, tx_delay, known: bool| {
            let mut t = config::TncSettings { port: port.into(), tx_delay, ..Default::default() };
            if known {
                t.kiss_checksum = KissChecksum::Smack;
                t.kiss_init = vec!["KISS ON".into(), "RESTART".into()];
                t.kiss_leave = true;
                t.kiss_exit = vec!["X".into()];
            }
            Device::new(DeviceKind::Kiss(t))
        };
        let (old, new) = (Knows::new(), Knows::from([KISS_SETTINGS.to_string()]));
        let now = text(vec![axudp("a"), kiss("COM3", 25, true), kiss("COM4", 25, false)]);
        let theirs = text(vec![kiss("COM4", 25, false), kiss("com3", 40, false)]);
        let all = text(vec![kiss("COM4", 25, false), kiss("com3", 40, true)]);
        assert_eq!(settings_back(&now, theirs.clone(), &old), all);
        assert_eq!(settings_back(&now, theirs.clone(), &new), theirs);
        let c = read(&now).unwrap();
        let mut device = kiss("COM3", 40, false).kind;
        assert!(kiss_settings_back(&c, &mut device, &old));
        assert_eq!(device, kiss("COM3", 40, true).kind);
        assert!(!kiss_settings_back(&c, &mut kiss("COM5", 40, false).kind, &old));
    }

    /// The same with ACKMODE, which came later; a checksum chosen there takes its place.
    #[test]
    fn an_older_window_does_not_clear_ackmode() {
        let kiss = |tx_delay, kiss_ack, kiss_checksum| {
            let port = "COM3".into();
            let t = config::TncSettings {
                port,
                tx_delay,
                kiss_ack,
                kiss_checksum,
                ..Default::default()
            };
            text(vec![Device::new(DeviceKind::Kiss(t))])
        };
        let old = Knows::from([KISS_SETTINGS.to_string()]);
        let new = Knows::from([KISS_SETTINGS.to_string(), KISS_ACK.to_string()]);
        let (none, smack) = (KissChecksum::None, KissChecksum::Smack);
        let now = kiss(25, true, none);
        let theirs = kiss(40, false, none);
        assert_eq!(settings_back(&now, theirs.clone(), &old), kiss(40, true, none));
        assert_eq!(settings_back(&now, theirs.clone(), &Knows::new()), kiss(40, true, none));
        assert_eq!(settings_back(&now, theirs.clone(), &new), theirs);
        let theirs = kiss(40, false, smack);
        assert_eq!(settings_back(&now, theirs.clone(), &old), theirs);
    }

    /// An older window changes a device whose name it does not know: the name stays. A window
    /// that knows names can clear it, and the older one that of an AXUDP device.
    #[test]
    fn an_older_window_does_not_clear_the_names() {
        let kiss = |port: &str, tx_delay, name: &str| {
            let (port, name) = (port.into(), name.into());
            let t = config::TncSettings { port, name, tx_delay, ..Default::default() };
            Device::new(DeviceKind::Kiss(t))
        };
        let flexnet = |name: &str| {
            Device::new(DeviceKind::Flexnet(config::FlexnetSettings { name: name.into() }))
        };
        let axudp = |name: &str| {
            let (host, name) = ("a".into(), name.into());
            Device::new(DeviceKind::Axudp(AxudpSettings { host, name, ..Default::default() }))
        };
        let (old, new) = (Knows::new(), Knows::from([DEVICE_NAMES.to_string()]));
        let now = [kiss("COM3", 25, "2 m"), flexnet("Nord"), axudp("DB0ABC"), kiss("COM4", 25, "")];
        let now = text(now.to_vec());
        let theirs = [kiss("COM4", 25, ""), flexnet(""), axudp(""), kiss("com3", 40, "")];
        let theirs = text(theirs.to_vec());
        let all = [kiss("COM4", 25, ""), flexnet("Nord"), axudp(""), kiss("com3", 40, "2 m")];
        assert_eq!(settings_back(&now, theirs.clone(), &old), text(all.to_vec()));
        assert_eq!(settings_back(&now, theirs.clone(), &new), theirs);
        let c = read(&now).unwrap();
        let mut device = kiss("COM3", 40, "").kind;
        assert!(device_settings_back(&c, &mut device, &mut vec![], &old));
        assert_eq!(device, kiss("COM3", 40, "2 m").kind);
    }

    /// An older window changes a device that is lent: it stays with the other Paxon. A window
    /// that knows of it takes it back.
    #[test]
    fn an_older_window_does_not_take_a_port_back() {
        let kiss = |port: &str, tx_delay, lent| {
            let t = config::TncSettings { port: port.into(), tx_delay, ..Default::default() };
            Device { lent, ..Device::new(DeviceKind::Kiss(t)) }
        };
        let (old, new) = (Knows::new(), Knows::from([LENDING.to_string()]));
        let paxon = || Device::new(DeviceKind::Paxon(Default::default()));
        let lending = |devices| {
            let mut c = Config { devices, ..Config::default() };
            c.set_experiment(config::Experiment::LendPorts, true);
            c.settings_toml().unwrap()
        };
        let now = lending(vec![kiss("COM3", 25, true), paxon(), kiss("COM4", 25, false)]);
        let theirs = text(vec![kiss("COM4", 25, false), kiss("COM3", 40, false)]);
        let all = lending(vec![kiss("COM4", 25, false), paxon(), kiss("COM3", 40, true)]);
        assert_eq!(settings_back(&now, theirs.clone(), &old), all);
        // (one that knows it has switched the experiment off)
        let new = &new | &Knows::from([paxcore::knows::device(&paxon().kind).unwrap().to_string()]);
        assert_eq!(settings_back(&now, theirs.clone(), &new), theirs);
    }

    /// An older window changes the level of a soundmodem keyed over CI-V: it goes on keying
    /// that way, unless another PTT or another sound card is chosen there.
    #[test]
    fn an_older_window_does_not_clear_the_civ_interface() {
        let sound = |output: &str, level, civ: bool, ptt| {
            let civ = civ.then(|| config::CivSettings { address: 0x94, ..Default::default() });
            let output = output.into();
            DeviceKind::Soundmodem(config::SoundmodemSettings {
                output,
                level,
                civ,
                ptt,
                ..Default::default()
            })
        };
        let none = PttMethod::None;
        let now = text(vec![axudp("a"), Device::new(sound("USB", 50, true, none))]);
        let (now, old) = (read(&now).unwrap(), Knows::from([KISS_SETTINGS.to_string()]));
        assert!(!device_settings_known(&old));
        let mut theirs = sound("USB", 40, false, none);
        assert!(device_settings_back(&now, &mut theirs, &mut vec![], &old));
        assert_eq!(theirs, sound("USB", 40, true, none));
        for mut other in [sound("USB", 40, false, PttMethod::Rts), sound("", 40, false, none)] {
            assert!(!device_settings_back(&now, &mut other, &mut vec![], &old));
        }
        let new = Knows::from([KISS_SETTINGS.to_string(), CIV_PTT.to_string()]);
        let mut theirs = sound("USB", 40, false, none);
        assert!(!device_settings_back(&now, &mut theirs, &mut vec![], &new));
    }

    /// Two transceivers on one sound card: an older window that changes a level and gives both
    /// modems back leaves each its channel and its number, and so does the port it starts again.
    #[test]
    fn an_older_window_does_not_mix_up_the_channels_of_a_sound_card() {
        use config::SoundChannel::{Left, Right};
        let modem = |ptt, level, right: bool, number| {
            Device::new(DeviceKind::Soundmodem(config::SoundmodemSettings {
                input: "USB".into(),
                ptt,
                level,
                input_channel: if right { Right } else { Left },
                output_channel: right.then_some(Right),
                number,
                ..Default::default()
            }))
        };
        let (rts, dtr) = (PttMethod::Rts, PttMethod::Dtr);
        let old = Knows::from([KISS_SETTINGS.to_string(), CIV_PTT.to_string()]);
        let now = text(vec![modem(rts, 50, false, 0), modem(dtr, 50, true, 2)]);
        let theirs = text(vec![modem(rts, 50, false, 0), modem(dtr, 40, false, 0)]);
        let all = text(vec![modem(rts, 50, false, 0), modem(dtr, 40, true, 2)]);
        assert_eq!(settings_back(&now, theirs, &old), all);
        let mut again = modem(dtr, 40, false, 0).kind;
        assert!(device_settings_back(&read(&now).unwrap(), &mut again, &mut vec![], &old));
        assert_eq!(again, modem(dtr, 40, true, 2).kind);
        // two alike: each gets the settings of its own
        let now = text(vec![modem(rts, 50, false, 0), modem(rts, 50, true, 2)]);
        let theirs = text(vec![modem(rts, 50, false, 0), modem(rts, 50, false, 0)]);
        assert_eq!(settings_back(&now, theirs, &old), now);
    }

    /// An older window changes the level of a soundmodem: the balance of its tones stays. One
    /// that knows it can take it away.
    #[test]
    fn an_older_window_does_not_level_the_tones() {
        let modem = |level, emphasis| {
            let s = config::SoundmodemSettings { level, emphasis, ..Default::default() };
            text(vec![Device::new(DeviceKind::Soundmodem(s))])
        };
        let old = Knows::from([CIV_PTT, SOUND_CHANNELS, DEVICE_NAMES].map(String::from));
        assert_eq!(settings_back(&modem(50, 4), modem(40, 0), &old), modem(40, 4));
        let mut new = old;
        new.insert(SOUND_EMPHASIS.into());
        assert_eq!(settings_back(&modem(50, 4), modem(40, 0), &new), modem(40, 0));
    }

    /// An older window shows 1200 baud for Robust Packet: the mode stays unless it chooses another
    /// one.
    #[test]
    fn an_older_window_does_not_end_robust_packet() {
        let modem = |level, baudrate| {
            let s = config::SoundmodemSettings { level, baudrate, ..Default::default() };
            text(vec![Device::new(DeviceKind::Soundmodem(s))])
        };
        let names = [CIV_PTT, SOUND_CHANNELS, SOUND_EMPHASIS, DEVICE_NAMES];
        let old = Knows::from(names.map(String::from));
        assert_eq!(settings_back(&modem(50, 600), modem(40, 1200), &old), modem(40, 600));
        assert_eq!(settings_back(&modem(50, 600), modem(40, 9600), &old), modem(40, 9600));
        let mut new = old;
        new.insert(ROBUST_PACKET.into());
        assert_eq!(settings_back(&modem(50, 600), modem(40, 1200), &new), modem(40, 1200));
    }

    /// An older window does not open the user access to everybody, on another UDP port neither.
    #[test]
    fn an_older_window_does_not_end_the_login() {
        let access = |local_port, login: bool| {
            let users = if login { vec!["DL1ABC password".to_string()] } else { vec![] };
            let s = AxudpUsersSettings { local_port, login, users, ..Default::default() };
            text(vec![Device::new(DeviceKind::AxudpUsers(s))])
        };
        let knows = [paxcore::knows::DEVICES, &[DEVICE_NAMES]].concat();
        let mut knows: Knows = knows.into_iter().map(String::from).collect();
        let now = access(10093, true);
        for port in [10093, 10094] {
            assert_eq!(settings_back(&now, access(port, false), &knows), access(port, true));
        }
        knows.insert(USER_LOGIN.into());
        assert_eq!(settings_back(&now, access(10093, false), &knows), access(10093, false));
    }

    /// An older window switches the status frames off: the filter of the monitor stays, in the
    /// file and in the core. A window that knows it can clear it.
    #[test]
    fn an_older_window_does_not_clear_the_filter_of_the_monitor() {
        let settings = |status, filter: &str| {
            let mut c = Config::default();
            c.monitor.status = status;
            (c.monitor.filter_calls, c.monitor.filter_port) = (filter.into(), filter.into());
            c.settings_toml().unwrap()
        };
        let old = Knows::from([KISS_SETTINGS.to_string()]);
        let new = Knows::from([KISS_SETTINGS.to_string(), MONITOR_FILTER.to_string()]);
        let now = settings(true, "X");
        assert_eq!(settings_back(&now, settings(false, ""), &old), settings(false, "X"));
        assert_eq!(settings_back(&now, settings(false, ""), &new), settings(false, ""));
        let mut theirs = Settings::default();
        filter_back(&now, &mut theirs, &new);
        assert_eq!(theirs, Settings::default());
        filter_back(&now, &mut theirs, &old);
        assert_eq!((theirs.monitor_calls.as_str(), theirs.monitor_radio.as_str()), ("X", "X"));
    }

    /// So does the greeting for the time without a window.
    #[test]
    fn an_older_window_does_not_clear_the_away_greeting() {
        let settings = |news: &str, away: &str| {
            let mut c = Config::default();
            (c.texts.news, c.texts.away_greeting) = (news.into(), away.into());
            c.settings_toml().unwrap()
        };
        let mut knows = Knows::from([KISS_SETTINGS.to_string(), MONITOR_FILTER.to_string()]);
        let now = settings("", "Away\n");
        let theirs = || settings("New\n", "");
        assert_eq!(settings_back(&now, theirs(), &knows), settings("New\n", "Away\n"));
        knows.insert(AWAY_GREETING.to_string());
        assert_eq!(settings_back(&now, theirs(), &knows), theirs());
    }

    /// A window that does not know the servers for other programs does not switch them off.
    #[test]
    fn an_older_window_does_not_clear_the_program_servers() {
        let settings = |news: &str, on: bool| {
            let mut c = Config::default();
            c.texts.news = news.into();
            (c.programs.kiss.on, c.programs.kiss.radio) = (on, "KISS:COM3:0".into());
            c.settings_toml().unwrap()
        };
        let mut knows = Knows::new();
        let now = settings("", true);
        let mut without = Config::default();
        without.texts.news = "New\n".into();
        let theirs = || without.settings_toml().unwrap();
        assert_eq!(settings_back(&now, theirs(), &knows), settings("New\n", true));
        knows.insert(PROGRAMS.to_string());
        assert!(!read(&settings_back(&now, theirs(), &knows)).unwrap().programs.kiss.on);
    }

    /// A window that does not know the memories of the transceivers does not delete them.
    #[test]
    fn an_older_window_does_not_delete_the_radio_memories() {
        let settings = |news: &str, name: &str| {
            let mut c = Config::default();
            c.texts.news = news.into();
            let radio = config::RadioSetting { frequency: 438_300_000, ..Default::default() };
            let memory = config::RadioMemory { name: name.into(), radio, ..Default::default() };
            c.radio_memories = Vec::from_iter((!name.is_empty()).then_some(memory));
            c.settings_toml().unwrap()
        };
        let mut knows = Knows::new();
        let now = settings("", "DB0ABC");
        let theirs = || settings("New\n", "");
        assert_eq!(settings_back(&now, theirs(), &knows), settings("New\n", "DB0ABC"));
        knows.insert(RADIO.to_string());
        assert!(read(&settings_back(&now, theirs(), &knows)).unwrap().radio_memories.is_empty());
    }

    /// The UI frames stay on the device the older window does not know.
    #[test]
    fn the_ui_port_stays() {
        let old = Knows::new();
        let mut c = Config { devices: vec![axudp("a"), agwpe()], ..Config::default() };
        let id = |c: &Config, i: usize| paxon_engine::setup::ports(c)[i].1.info().id;
        c.monitor.ui_port = id(&c, 1);
        let now = c.settings_toml().unwrap();
        assert_eq!(ui_port(&now, &Some(ports(&[3, 5])), &old), Some(PortId(5)));
        c.monitor.ui_port = id(&c, 0);
        assert_eq!(ui_port(&c.settings_toml().unwrap(), &None, &old), None);
    }
}
