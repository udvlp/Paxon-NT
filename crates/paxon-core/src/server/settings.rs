//! The settings file the clients read and change the core's settings in
//! ([`Command::CoreSettings`], [`Command::PutCoreSettings`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use config::{Config, DeviceKind};
use paxcore::{Command, Event, PortId, PortsChanged, RequestId};
use paxon_base::log;
use paxon_engine::host;
use paxon_engine::state::Change;
use paxon_link::transport::listen_address;

use super::hub::Hub;
use crate::hidden;

/// The settings file and who changed it last.
#[derive(Default)]
pub(super) struct SettingsFile {
    /// None: a core without one.
    path: Option<PathBuf>,
    /// Who changed the core's settings last (told when a change is refused).
    changed_by: Option<String>,
    /// What the next change may be made from besides the file as it is.
    accepted: Option<Accepted>,
    ports: Ports,
}

/// The port of each device in the order of the settings ([`Command::DeviceNumbers`]).
type Numbers = Vec<Option<PortId>>;

/// The ports of the devices of the file. A window tells them before the settings they are for,
/// and another window may come in between: those of settings refused are for no device of the file.
#[derive(Default)]
struct Ports {
    /// Those told with the settings of the file.
    file: Option<Numbers>,
    /// Those a client has told since; None: another client's settings came first.
    told: BTreeMap<u64, Option<Numbers>>,
}

impl Ports {
    /// The ports of the devices in the file; `now`: those told last.
    fn numbers_of_file(&self, now: &Option<Numbers>) -> Option<Numbers> {
        match self.told.values().any(Option::is_some) {
            true => self.file.clone(),
            false => now.clone(),
        }
    }
}

/// Settings that are as good as those of the file.
struct Accepted {
    /// The revision of the file they are for.
    file: u64,
    /// The revisions of the settings as a window sent them (one that knows other fields than
    /// the core reads them otherwise, CC-18) and of those that differ in the beacons alone,
    /// which no window changes this way ([`hidden::beacons_back`]); the oldest first.
    bases: Vec<u64>,
}

/// The bases kept at most: as many changes of beacons as a window may be ahead of the core.
const BASES: usize = 16;

impl SettingsFile {
    pub(super) fn new(path: Option<PathBuf>) -> SettingsFile {
        SettingsFile { path, ..SettingsFile::default() }
    }

    /// Settings of the revision `base` are as good as those of the file, whose revision is
    /// `file`.
    fn accept(&mut self, base: u64, file: u64) {
        let a = match &mut self.accepted {
            Some(a) if a.file == file => a,
            a => a.insert(Accepted { file, bases: Vec::new() }),
        };
        if a.bases.contains(&base) {
            return;
        }
        if a.bases.len() == BASES {
            a.bases.remove(0);
        }
        a.bases.push(base);
    }

    /// Whether settings of the revision `base` were accepted for the file of the revision `file`.
    fn accepts(&self, base: u64, file: u64) -> bool {
        self.accepted.as_ref().is_some_and(|a| a.file == file && a.bases.contains(&base))
    }

    pub(super) fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The core's settings, if they can be read.
    fn text(&self) -> Option<String> {
        read_settings(self.path.as_deref()?).ok()
    }
}

impl Hub {
    /// The client `id` tells the ports of the devices; its settings follow.
    pub(super) fn ports_told(&mut self, id: u64, numbers: &Numbers) {
        self.settings.ports.told.insert(id, Some(numbers.clone()));
        self.device_numbers = Some(numbers.clone());
    }

    /// The settings of the client `id` are in the file (`changed`: they were others before), and
    /// so are the ports it has told for them.
    fn ports_taken(&mut self, id: u64, changed: bool) {
        let ports = &mut self.settings.ports;
        ports.told.retain(|k, _| self.clients.all.contains_key(k));
        let own = ports.told.remove(&id).flatten();
        if own.is_some() {
            self.device_numbers = own;
            ports.file = self.device_numbers.clone();
        } else if ports.told.is_empty() {
            ports.file = self.device_numbers.clone();
        }
        if changed {
            ports.told.values_mut().for_each(|n| *n = None);
        }
    }

    /// The settings of the client `id` are refused: the ports it has told are for none of the
    /// file.
    fn ports_refused(&mut self, id: u64) {
        if self.settings.ports.told.remove(&id).is_some() {
            self.device_numbers = self.settings.ports.file.clone();
        }
    }

    /// The core's settings for the client `id`.
    pub(super) fn core_settings(&mut self, id: u64, request: RequestId) {
        let path = self.settings.path.as_deref();
        let settings = path.map_or_else(String::new, |p| {
            read_settings(p).unwrap_or_else(|e| {
                log::error(format_args!("settings not read: {e}"));
                String::new()
            })
        });
        let e = Event::CoreSettings {
            request: self.clients.ask(id, request),
            settings,
            device_numbers: self.device_numbers.clone(),
            folders: path.map(|p| paxon_engine::state::default_folders(p.parent())),
        };
        self.clients.pass_on(e);
    }

    /// The core's settings `text` of the client `id`, made from those of the revision `base`,
    /// into the settings file.
    pub(super) fn put_core_settings(&mut self, id: u64, text: String, base: Option<u64>) {
        let Some(p) = self.settings.path.clone() else { return };
        let client = self.clients.all.get(&id);
        let who = client.map(|c| c.name.clone()).unwrap_or_default();
        let knows = client.map(|c| c.knows.clone()).unwrap_or_default();
        // made from settings that have changed since, or from none though the file has some (a
        // window that did not get them, CC-3): refused
        let now = read_settings(&p).ok();
        let current = |base: u64, now: &str| {
            // (the client has them as it was told them, `crate::hidden`)
            config::revision(&hidden::shown(now, &knows)) == base
                || self.settings.accepts(base, config::revision(now))
        };
        if let Some(now) = &now
            && !base.is_some_and(|b| current(b, now))
        {
            let by = self.settings.changed_by.clone().unwrap_or_else(|| {
                p.file_name().unwrap_or_default().to_string_lossy().into_owned()
            });
            log::info(format_args!("settings of \"{who}\" refused: changed meanwhile by \"{by}\""));
            self.ports_refused(id);
            let e = Event::CoreSettingsRefused {
                by,
                settings: now.clone(),
                device_numbers: self.device_numbers.clone(),
            };
            self.clients.tell_one(e, id);
            return;
        }
        // (the revision the client goes on from is that of its own text)
        let theirs = config::revision(&text);
        let before = now.clone();
        let mut beacons = Vec::new();
        let text = match &now {
            Some(now) => {
                let text = hidden::settings_back(now, text, &knows);
                hidden::beacons_back(now, text, &mut beacons)
            }
            None => text,
        };
        match write_settings(&p, &text) {
            Ok(true) => {
                log::info(format_args!("settings changed by \"{who}\""));
                self.settings.changed_by = Some(who);
                self.ports_taken(id, true);
                let written = read_settings(&p).ok();
                self.settings.accepted = None;
                if let Some(n) = &written {
                    self.settings.accept(theirs, config::revision(n));
                }
                // the other windows take them over
                if let Some(settings) = written {
                    self.tell_changed(settings, id);
                }
                self.take_over(&p);
                if let Some(before) = before {
                    give_back(&before, &text);
                }
            }
            Ok(false) => {
                if let Some(now) = &now {
                    self.settings.accept(theirs, config::revision(now));
                }
                // (the same devices may have other ports)
                self.ports_taken(id, false);
                self.tell_lent();
            }
            Err(e) => log::error(format_args!("settings not written: {e}")),
        }
        // (the core has them written itself)
        for beacon in beacons {
            self.core.send(Command::PutBeacon { id: 0, beacon });
        }
    }

    /// What the server itself takes from the settings file just written.
    fn take_over(&mut self, path: &Path) {
        let Ok(c) = Config::load_core_tolerant(path) else { return };
        let c = c.value;
        self.core.devices_written(by_port(&c.devices, self.device_numbers.as_deref()));
        self.core.lent_written(lent(&c.devices, self.device_numbers.as_deref()));
        self.core.disabled_written(host::disabled_devices(&c));
        self.core.programs_written(c.programs);
        // the texts to stations in the language now set
        if let Some(l) = i18n::Language::from_code(&c.general.language) {
            i18n::set_language(l);
        }
        // other computers reach it at the address now set
        self.network.set(listen_address(&c.general.listen), &self.spawn);
    }

    /// Tells the core which ports are lent. Never with the ports of [`Command::DeviceNumbers`]
    /// before the devices they are for are in the file: it would be told of the wrong ports.
    fn tell_lent(&self) {
        let Some(p) = self.settings.path.as_deref() else { return };
        if let Ok(c) = Config::load_core_tolerant(p) {
            self.core.lent_written(lent(&c.value.devices, self.device_numbers.as_deref()));
        }
    }

    /// The client `id` gives the port `port` ([`paxcore::LentPort::id`]) back: it is lent no
    /// longer.
    pub(super) fn return_port(&mut self, id: u64, port: &str) {
        let Some(p) = self.settings.path.clone() else { return };
        let Ok(c) = Config::load_core_tolerant(&p) else { return };
        let mut c = c.value;
        let node_id = |d: &config::Device| {
            let spec = paxon_engine::specs::device_spec(&d.kind);
            spec.map(|s| s.info().node_id()).unwrap_or_default()
        };
        let ids: Vec<String> = c.devices.iter().map(node_id).collect();
        let device = paxcore::PortInfo::named(&ids, port).map(|i| &mut c.devices[i]);
        let Some(d) = device.filter(|d| d.is_lent()) else { return };
        d.lent = false;
        let who = self.clients.all.get(&id).map(|c| c.name.clone()).unwrap_or_default();
        let written = c.settings_toml().map_err(|e| e.to_string());
        match written.and_then(|t| write_settings(&p, &t)).and_then(|_| read_settings(&p)) {
            Ok(settings) => {
                log::info(format_args!("port {port} given back by \"{who}\""));
                self.settings.changed_by = Some(who);
                self.settings.accepted = None;
                // (no client has the number 0: all are told)
                self.tell_changed(settings, 0);
                self.take_over(&p);
            }
            Err(e) => log::error(format_args!("settings not written: {e}")),
        }
    }

    /// The core has changed settings itself, `by` the sysop of the node or for a client (empty):
    /// into the settings file and to the clients.
    pub(super) fn settings_changed(&mut self, by: String, change: Change) {
        let Some(p) = self.settings.path.as_deref() else { return };
        let mut accepted = Vec::new();
        let moved = matches!(change, Change::Ports(_));
        let renamed = matches!(&change, Change::Ports(c) if !c.renamed.is_empty());
        let written = match change {
            Change::Devices(devices) => {
                let before = read_settings(p).ok();
                let written = write_devices(p, devices, self.device_numbers.as_deref());
                // (a window that has tuned a transceiver may have written it as well)
                if written.as_ref().ok() == before.as_ref() && before.is_some() {
                    return;
                }
                written
            }
            Change::Ports(ports) => {
                // (not those a window has told for settings still to come)
                let mut numbers = self.settings.ports.numbers_of_file(&self.device_numbers);
                let written = write_ports(p, ports, &mut numbers);
                if written.is_ok() {
                    self.settings.ports.told.values_mut().for_each(|n| *n = None);
                    self.settings.ports.file.clone_from(&numbers);
                    self.device_numbers = numbers;
                }
                written
            }
            Change::Beacons(beacons) => {
                // settings made from those before are none of before: they take the beacons of
                // the file anyway (`hidden::beacons_back`)
                if let Ok(before) = read_settings(p).map(|now| config::revision(&now)) {
                    let a = self.settings.accepted.take().filter(|a| a.file == before);
                    accepted = a.map(|a| a.bases).unwrap_or_default();
                    accepted.push(before);
                }
                write_beacons(p, beacons)
            }
        };
        match written {
            Ok(settings) => {
                self.settings.changed_by = Some(by).filter(|by| !by.is_empty());
                self.settings.accepted = None;
                for base in accepted {
                    self.settings.accept(base, config::revision(&settings));
                }
                if moved && let Ok(c) = Config::from_toml_tolerant(&settings) {
                    // (their places)
                    self.core.disabled_written(host::disabled_devices(&c.value));
                    // (the servers for other programs stay on their ports)
                    if renamed {
                        self.core.programs_written(c.value.programs);
                    }
                }
                // (no client has the number 0: all are told)
                self.tell_changed(settings, 0);
            }
            Err(e) => log::error(format_args!("settings not written: {e}")),
        }
    }

    /// The settings as they are now, to every client but `id`.
    fn tell_changed(&mut self, settings: String, id: u64) {
        let device_numbers = self.device_numbers.clone();
        self.clients.tell_others(Event::CoreSettingsChanged { settings, device_numbers }, id);
    }

    /// Puts back into `command` what the client `id` was not told of the settings
    /// (`crate::hidden`).
    pub(super) fn restore_hidden(&self, id: u64, command: &mut Command) {
        let Some(c) = self.clients.all.get(&id) else { return };
        if let Command::AddPort { device, .. } = command
            && (!hidden::device_settings_known(&c.knows) || matches!(device, DeviceKind::Node(_)))
            && let Some(p) = self.settings.path.as_deref()
            && let Ok(now) = Config::load_core_tolerant(p)
        {
            hidden::device_settings_back(&now.value, device, &mut vec![], &c.knows);
            if let DeviceKind::Node(n) = device {
                n.beacons = hidden::beacon_lines(&now.value).to_vec();
            }
        }
        if let Command::Settings { settings } = command
            && !c.knows.contains(paxcore::knows::MONITOR_FILTER)
            && let Some(now) = self.settings.text()
        {
            hidden::filter_back(&now, settings, &c.knows);
        }
        if matches!(command, Command::DeviceNumbers { .. } | Command::Settings { .. })
            && !hidden::knows_all(&c.knows)
            && let Some(now) = self.settings.text()
        {
            match command {
                Command::DeviceNumbers { numbers } => {
                    let theirs = std::mem::take(numbers);
                    *numbers = hidden::numbers_back(&now, &self.device_numbers, theirs, &c.knows);
                }
                Command::Settings { settings } if settings.ui_port.is_none() => {
                    settings.ui_port = hidden::ui_port(&now, &self.device_numbers, &c.knows);
                }
                _ => {}
            }
        }
    }
}

/// What the core has changed at its end, into the settings file `path`: no client is there any
/// more to be told.
pub(super) fn write_last(path: &Path, change: Change, numbers: &mut Option<Numbers>) {
    let written = match change {
        Change::Devices(devices) => write_devices(path, devices, numbers.as_deref()),
        Change::Ports(ports) => write_ports(path, ports, numbers),
        Change::Beacons(beacons) => write_beacons(path, beacons),
    };
    if let Err(e) = written {
        log::error(format_args!("settings not written: {e}"));
    }
}

/// The core's settings in the settings file `path` (as far as they can be read).
fn read_settings(path: &Path) -> Result<String, String> {
    let c = Config::load_core_tolerant(path).map_err(|e| format!("{}: {e}", path.display()))?;
    c.value.settings_toml().map_err(|e| e.to_string())
}

/// The core's settings `text` into the settings file `path`; the run state there stays.
/// True: they have changed.
fn write_settings(path: &Path, text: &str) -> Result<bool, String> {
    let fail = |e: config::Error| format!("{}: {e}", path.display());
    let now = Config::load_core_tolerant(path).map_err(fail)?;
    if now.newer.is_some() {
        return Err(format!("{}: written by a newer Paxon", path.display()));
    }
    let changed = now.value.settings_toml().map_err(fail)? != text;
    let new = now.value.with_core_settings(text).map_err(fail)?;
    // (written also unchanged: a file of before is split then)
    new.value.save_core(path).map_err(fail)?;
    Ok(changed)
}

/// The ports of the devices that are lent; `numbers` as for [`by_port`].
fn lent(devices: &[config::Device], numbers: Option<&[Option<PortId>]>) -> Vec<PortId> {
    let places = (0..devices.len()).filter(|&i| devices[i].is_lent());
    let port = |i: usize| match numbers {
        Some(n) => n.get(i).copied().flatten(),
        None => Some(PortId(i as u32)),
    };
    places.filter_map(port).collect()
}

/// Gives the ports of other Paxons back whose devices are in the settings `before` and no longer
/// in `after`. (With another access line a device is still the same one.)
fn give_back(before: &str, after: &str) {
    let borrowed = |text: &str| {
        let c = Config::from_toml_tolerant(text).map(|l| l.value).unwrap_or_default();
        let paxon = |d: config::Device| match d.kind {
            DeviceKind::Paxon(p) => Some(p),
            _ => None,
        };
        c.devices.into_iter().filter_map(paxon).collect::<Vec<_>>()
    };
    let (before, after) = (borrowed(before), borrowed(after));
    if after.len() < before.len() {
        let id = |p: &config::PaxonSettings| DeviceKind::Paxon(p.clone()).device_id();
        for p in before.into_iter().filter(|p| !after.iter().any(|a| id(a) == id(p))) {
            std::thread::spawn(move || crate::borrow::give_back(&p));
        }
    }
}

/// The devices of the settings with their ports; `numbers`: the port of each (None: its place).
fn by_port(
    devices: &[config::Device],
    numbers: Option<&[Option<PortId>]>,
) -> Vec<(PortId, DeviceKind)> {
    let port = |i: usize| match numbers {
        Some(n) => n.get(i).copied().flatten(),
        None => Some(PortId(i as u32)),
    };
    let devices = devices.iter().enumerate();
    devices.filter_map(|(i, d)| Some((port(i)?, d.kind.clone()))).collect()
}

/// The beacons into the settings file `path`. The settings as they are then.
fn write_beacons(path: &Path, beacons: Vec<config::BeaconSettings>) -> Result<String, String> {
    let now = Config::load_core_tolerant(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut new = now.value;
    // (those still there as lines of PaxNet are among them)
    paxon_engine::beacons::take_lines(&mut new);
    new.beacons = beacons;
    let text = new.settings_toml().map_err(|e| e.to_string())?;
    write_settings(path, &text)?;
    read_settings(path)
}

/// Devices that have come, gone or got another partner into the settings file `path`, and the
/// servers for other programs on their ports; `numbers`: the port of each device there (None:
/// its place), then those of the new list. The settings as they are then.
fn write_ports(
    path: &Path,
    ports: PortsChanged,
    numbers: &mut Option<Numbers>,
) -> Result<String, String> {
    let now = Config::load_core_tolerant(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut new = now.value;
    let mut places = match &*numbers {
        Some(n) => n.clone(),
        None => (0..new.devices.len()).map(|i| Some(PortId(i as u32))).collect(),
    };
    places.resize(new.devices.len(), None);
    let place = |places: &Numbers, port| places.iter().position(|p| *p == Some(port));
    for (port, kind) in ports.changed {
        // (the list may have changed since: only a device of the same kind)
        let same = |d: &&mut config::Device| {
            std::mem::discriminant(&d.kind) == std::mem::discriminant(&kind)
        };
        match place(&places, port).map(|i| &mut new.devices[i]).filter(same) {
            Some(d) => d.kind = kind,
            None => return Err(format!("no such device: {}", port.0)),
        }
    }
    for port in ports.removed {
        if let Some(i) = place(&places, port) {
            new.devices.remove(i);
            places.remove(i);
        }
    }
    for (port, kind) in ports.added {
        new.devices.push(config::Device::new(kind));
        places.push(Some(port));
    }
    let config::Programs { kiss, agwpe } = &mut new.programs;
    for server in [kiss, agwpe] {
        if let Some((_, name)) = ports.renamed.iter().find(|(old, _)| *old == server.radio) {
            server.radio.clone_from(name);
        }
    }
    let text = new.settings_toml().map_err(|e| e.to_string())?;
    write_settings(path, &text)?;
    *numbers = Some(places);
    read_settings(path)
}

/// Devices with other settings into the settings file `path`, by their ports; `numbers`: the
/// port of each device there (None: its place). The settings as they are then.
fn write_devices(
    path: &Path,
    devices: Vec<(PortId, DeviceKind)>,
    numbers: Option<&[Option<PortId>]>,
) -> Result<String, String> {
    let now = Config::load_core_tolerant(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut new = now.value;
    for (port, kind) in devices {
        let i = match numbers {
            Some(n) => n.iter().position(|p| *p == Some(port)),
            None => Some(port.0 as usize),
        };
        let device = i.and_then(|i| new.devices.get_mut(i));
        // (the list may have changed since: only a device of the same kind)
        let same = |d: &&mut config::Device| {
            std::mem::discriminant(&d.kind) == std::mem::discriminant(&kind)
        };
        match device.filter(same) {
            Some(d) => d.kind = kind,
            None => return Err(format!("no such device: {}", port.0)),
        }
    }
    let text = new.settings_toml().map_err(|e| e.to_string())?;
    write_settings(path, &text)?;
    read_settings(path)
}
