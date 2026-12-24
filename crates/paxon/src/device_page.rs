//! The device page of the settings dialog with its dialogs: adding a device, the settings of
//! each kind of device and what applying the page does to the running devices.
//!
//! The page keeps the devices as the dialog shows them; each knows the port it runs as in the
//! core (none while added and not applied) and its settings as last applied. Applying gives the
//! settings of the devices in their new order and the commands for the core.

use std::collections::BTreeMap;

use crate::status_text::StatusText;
use config::{
    AgwpeSettings, AxudpSettings, Device, DeviceKind, DirewolfSettings, HostmodeSerialSettings,
    KissChecksum, NodeSettings, Pr430Settings, SoundmodemSettings, TncSettings,
};
use devices::pr430;
use paxcore::{DeviceStatus, Hardware, PortId, RadioId, SignalStats};
use widgets::lists::{self, Row, RowCheck};
use widgets::widget::{DialogResult, Kind};
use widgets::{Control, Fonts};

use crate::controls::{
    checked, combo_text, items, memo_lines, parse_clamped, read_number, selected, set_caption,
    set_checked, set_enabled, set_items, set_memo_lines, set_selected, set_text, set_visible, text,
};
use crate::dialogs::{MsgButton, message_box};
use crate::forms::add_device::id as add_dev;
use crate::forms::agwpe_device::id as agwpe;
use crate::forms::ax25_page;
use crate::forms::axudp_device::id as axudp;
use crate::forms::devices::id as dev;
use crate::forms::flexnet_device::id as flexnet;
use crate::forms::hostmode_device::id as hostmode;
use crate::forms::message_box::id as msg_box;
use crate::forms::node_device::id as node;
use crate::forms::pr430_device::id as pr430_form;
use crate::forms::soundmodem_device::id as soundmodem;
use crate::forms::tnc_device::id as tnc;

/// The most devices the page holds.
pub const MAX_DEVICES: usize = 32;

/// The name of the list view of the page.
pub const LIST: &str = dev::DEVICE_LIST;

/// The baud rates offered for KISS and 6PACK.
const TNC_BAUDRATES: [u32; 8] = [1200, 4800, 9600, 19200, 38400, 57600, 115200, 230400];

/// The baud rates offered for hostmode.
const HOSTMODE_BAUDRATES: [u32; 7] = [4800, 9600, 19200, 38400, 57600, 115200, 230400];

/// Limits of the AX.25 page.
const MIN_RTT: i64 = 200;
const MAX_RTT: i64 = 300_000;
const MAX_T2: i64 = 300_000;
const MAX_T3: i64 = 30_000;
/// @L in seconds (the text has it in 10 ms, at most 360000).
const MAX_OUTAGE: i64 = 3600;

/// A kind of device, without its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceClass {
    Sixpack,
    Aatis,
    Agwpe,
    Axudp,
    Direwolf,
    Hostmode,
    Kiss,
    Flexnet,
    Node,
    Pr430,
    Soundmodem,
}

impl DeviceClass {
    /// The kinds, sorted by name.
    pub const ALL: [DeviceClass; 11] = [
        DeviceClass::Sixpack,
        DeviceClass::Aatis,
        DeviceClass::Agwpe,
        DeviceClass::Axudp,
        DeviceClass::Direwolf,
        DeviceClass::Hostmode,
        DeviceClass::Kiss,
        DeviceClass::Node,
        DeviceClass::Flexnet,
        DeviceClass::Pr430,
        DeviceClass::Soundmodem,
    ];

    /// Whether the add dialog offers the kind for a core on `system` (as
    /// [`Hardware::system`] names it): FlexNet only on Windows, none the core does not know
    /// (`unknown`, [`DeviceContext::unknown`]).
    pub fn offered(self, system: &str, unknown: &[DeviceClass]) -> bool {
        !unknown.contains(&self) && (self != DeviceClass::Flexnet || system == "windows")
    }

    /// The kinds the core does not know, one of before ([`paxcore::CoreLink::drives`]).
    pub fn unknown_to(core: &dyn paxcore::CoreLink) -> Vec<DeviceClass> {
        DeviceClass::ALL.into_iter().filter(|c| !core.drives(&c.new_device())).collect()
    }

    /// The kind of a device of the settings.
    pub fn of(k: &DeviceKind) -> DeviceClass {
        match k {
            DeviceKind::Kiss(_) => DeviceClass::Kiss,
            DeviceKind::Sixpack(_) => DeviceClass::Sixpack,
            DeviceKind::Aatis(_) => DeviceClass::Aatis,
            DeviceKind::Direwolf(_) => DeviceClass::Direwolf,
            DeviceKind::Agwpe(_) => DeviceClass::Agwpe,
            DeviceKind::Axudp(_) => DeviceClass::Axudp,
            DeviceKind::Flexnet => DeviceClass::Flexnet,
            DeviceKind::Node(_) => DeviceClass::Node,
            DeviceKind::HostmodeSerial(_) => DeviceClass::Hostmode,
            DeviceKind::Pr430(_) => DeviceClass::Pr430,
            DeviceKind::Soundmodem(_) => DeviceClass::Soundmodem,
        }
    }

    /// The name of the kind, as the lists show it (the same in every language).
    pub fn name(self) -> &'static str {
        match self {
            DeviceClass::Sixpack => "6PACK",
            DeviceClass::Aatis => "AATiS",
            DeviceClass::Agwpe => "AGWPE",
            DeviceClass::Axudp => "AXUDP",
            DeviceClass::Direwolf => "Direwolf",
            DeviceClass::Hostmode => "Hostmode",
            DeviceClass::Kiss => "KISS",
            DeviceClass::Flexnet => "PC/FlexNet",
            DeviceClass::Node => "PaxNet",
            DeviceClass::Pr430 => "PR430",
            DeviceClass::Soundmodem => "Soundmodem",
        }
    }

    /// A new device of the kind with its default settings.
    pub fn new_device(self) -> DeviceKind {
        match self {
            DeviceClass::Sixpack => DeviceKind::Sixpack(TncSettings::default()),
            DeviceClass::Aatis => DeviceKind::Aatis(TncSettings::default()),
            DeviceClass::Agwpe => DeviceKind::Agwpe(AgwpeSettings::default()),
            DeviceClass::Axudp => DeviceKind::Axudp(AxudpSettings::default()),
            DeviceClass::Direwolf => DeviceKind::Direwolf(DirewolfSettings::default()),
            DeviceClass::Hostmode => DeviceKind::HostmodeSerial(HostmodeSerialSettings::default()),
            DeviceClass::Kiss => DeviceKind::Kiss(TncSettings::default()),
            DeviceClass::Flexnet => DeviceKind::Flexnet,
            DeviceClass::Node => DeviceKind::Node(NodeSettings::default()),
            DeviceClass::Pr430 => DeviceKind::Pr430(Pr430Settings::default()),
            DeviceClass::Soundmodem => DeviceKind::Soundmodem(SoundmodemSettings::default()),
        }
    }

    /// The form of the settings dialog of the kind.
    pub fn form(self) -> &'static str {
        match self {
            DeviceClass::Kiss
            | DeviceClass::Sixpack
            | DeviceClass::Aatis
            | DeviceClass::Direwolf => tnc::FORM,
            DeviceClass::Agwpe => agwpe::FORM,
            DeviceClass::Axudp => axudp::FORM,
            DeviceClass::Flexnet => flexnet::FORM,
            DeviceClass::Node => node::FORM,
            DeviceClass::Hostmode => hostmode::FORM,
            DeviceClass::Pr430 => pr430_form::FORM,
            DeviceClass::Soundmodem => soundmodem::FORM,
        }
    }
}

/// What the program knows about a port, as the page shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PortView {
    pub status: Option<DeviceStatus>,
    /// The status text, e.g. "Bereit - host:port".
    pub text: String,
    /// The radio ports of a link device (handle, name).
    pub radio: Vec<(RadioId, String)>,
    /// How the soundmodem receives, while a window shows it.
    pub signal: Option<SignalStats>,
    /// What a link device says about itself ("PC/FlexNet Kernel Version 3.3h mit
    /// Digipeater-Modul"); empty before it has.
    pub version: String,
}

/// The running devices when the dialog opens.
#[derive(Clone, Debug, Default)]
pub struct DeviceContext {
    /// The core's port of each device of the settings, in their order.
    pub ports: Vec<PortId>,
    /// The next unused port number.
    pub next_port: PortId,
    pub views: BTreeMap<PortId, PortView>,
    /// The devices of the computer of the core, as last told ([`paxcore::Event::Hardware`]).
    pub hardware: Hardware,
    /// The kinds of device the core does not know ([`DeviceClass::unknown_to`]).
    pub unknown: Vec<DeviceClass>,
}

/// No devices (tests).
#[cfg(test)]
static NO_HARDWARE: Hardware = Hardware {
    serial_ports: Vec::new(),
    modems: Vec::new(),
    sound_inputs: Vec::new(),
    sound_outputs: Vec::new(),
    interfaces: Vec::new(),
    system: String::new(),
    civ_ptt: false,
    sound_channels: false,
};

/// The operating system of the core's computer; that of the window for a core of before,
/// which does not tell it.
fn core_system(hardware: &Hardware) -> &str {
    if hardware.system.is_empty() { std::env::consts::OS } else { &hardware.system }
}

/// The core runs on Windows: serial ports are COM1..COM255.
fn core_on_windows(hardware: &Hardware) -> bool {
    core_system(hardware) == "windows"
}

impl DeviceContext {
    /// The devices numbered as they are in the settings.
    pub fn numbered(count: usize) -> DeviceContext {
        DeviceContext {
            ports: (0..count as u32).map(PortId).collect(),
            next_port: PortId(count as u32),
            views: BTreeMap::new(),
            hardware: Hardware::default(),
            unknown: Vec::new(),
        }
    }
}

/// What applying the page asks of the core, in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceOp {
    /// End the port (removed device, or before it starts again).
    Remove { port: PortId },
    /// Start the device `index` of the applied settings as `port`.
    Start { port: PortId, index: usize },
    /// New links of the port use these layer 2 parameters.
    SetParams { port: PortId, params: ax25::Params },
    /// New init commands for the hostmode TNC of the port.
    SetInit { port: PortId, lines: Vec<String> },
    /// New deinit commands for the hostmode TNC of the port.
    SetDeinit { port: PortId, lines: Vec<String> },
    /// A new keepalive time of the running AXUDP port.
    SetKeepalive { port: PortId, seconds: u32 },
}

#[derive(Clone, Debug)]
struct Entry {
    /// The settings as the dialog has them.
    device: Device,
    /// As last applied; None for a device added and not applied.
    applied: Option<DeviceKind>,
    port: Option<PortId>,
    /// Runs in the core as `port`: applied and not disabled.
    started: bool,
    /// Changed in its settings dialog since the last apply.
    changed: bool,
    /// The parameter column of the list.
    param_text: String,
}

/// A dialog of the page that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceModal {
    /// The add dialog with these kinds in its list.
    Add(Vec<DeviceClass>),
    /// "Gerät wirklich entfernen?" for the device in this row.
    Remove(usize),
    /// The settings dialog of the device in this row.
    Properties(usize),
    /// A message only.
    Message,
}

#[derive(Clone, Debug, Default)]
pub struct DevicePage {
    entries: Vec<Entry>,
    /// Removed and not applied, still running.
    deleted: Vec<Entry>,
    next_port: PortId,
    views: BTreeMap<PortId, PortView>,
    /// The devices of the computer of the core, for the lists of the device dialogs.
    hardware: Hardware,
    /// The kinds of device the core does not know.
    unknown: Vec<DeviceClass>,
}

fn tnc_text(t: &TncSettings) -> String {
    if t.port.is_empty() { "-".into() } else { format!("{}, {}", t.port, t.baudrate) }
}

/// The parameters of an AATiS modem: its name (empty: the first one found) and the mode.
fn aatis_text(t: &TncSettings) -> String {
    let p = devices::tnc::TncParams {
        port: t.port.clone(),
        baudrate: t.baudrate,
        ..Default::default()
    };
    devices::aatis::ready_text(&p)
}

/// The parameter column of a PR430: the port and the frequency to set.
fn pr430_text(p: &Pr430Settings) -> String {
    if p.port.is_empty() {
        "-".into()
    } else if p.frequency == 0 {
        p.port.clone()
    } else {
        format!("{}, {}", p.port, pr430::frequency_text(p.frequency, p.shift))
    }
}

/// A frequency in MHz for the PR430 dialog: "438.300", "438.3125"; empty for 0.
fn mhz_text(hz: u32) -> String {
    if hz == 0 {
        return String::new();
    }
    let mut s = format!("{}.{:06}", hz / 1_000_000, hz % 1_000_000);
    while s.ends_with('0') && s.len() > s.find('.').map_or(0, |d| d + 4) {
        s.pop();
    }
    s
}

/// The frequency typed in the PR430 dialog, in MHz with a point or a comma, on the 12.5 kHz
/// raster: Hz; 0 for an empty field, None for a text that is no frequency of the bands.
fn parse_mhz(text: &str) -> Option<u32> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Some(0);
    }
    let mhz: f64 = t.parse().ok().filter(|v: &f64| v.is_finite())?;
    let hz = ((mhz * 1e6 / 12_500.0).round() * 12_500.0) as u32;
    config::pr430_takes(hz).then_some(hz)
}

/// A shift as the PR430 dialog lists it: "0.0", "+1.6", "-7.6".
fn shift_text(shift: i32) -> String {
    if shift == 0 {
        return "0.0".into();
    }
    let steps = shift.unsigned_abs() / 100_000;
    let sign = if shift < 0 { '-' } else { '+' };
    format!("{sign}{}.{}", steps / 10, steps % 10)
}

/// The shifts of the PR430 dialog: the usual ones, and `current` if it is
/// another one.
fn shift_values(current: i32) -> Vec<i32> {
    let mut v = pr430::SHIFTS.to_vec();
    if !v.contains(&current) {
        v.push(current);
        v.sort_unstable();
    }
    v
}

/// The parameters of Direwolf: its address "host:port".
fn direwolf_text(d: &DirewolfSettings) -> String {
    let address = devices::tnc::tcp_address(&d.host, d.port.clamp(1, 65535) as u16);
    if address.is_empty() { "-".into() } else { address }
}

/// The parameters of AGWPE: the server's address "host:port", and its radio port unless it is
/// the first ("host:port #2").
fn agwpe_text(a: &AgwpeSettings) -> String {
    let address = devices::tnc::tcp_address(&a.host, a.port.clamp(1, 65535) as u16);
    match a.radio_port {
        _ if address.is_empty() => "-".into(),
        0 | 1 => address,
        n => format!("{address} #{n}"),
    }
}

/// The parameters of a soundmodem: the recording device and the mode.
fn soundmodem_text(s: &SoundmodemSettings) -> String {
    match crate::setup::device_spec(&DeviceKind::Soundmodem(s.clone())) {
        Some(crate::ports::DeviceSpec::Tnc(_, p)) => devices::soundmodem::ready_text(&p),
        _ => "-".into(),
    }
}

/// The parameters of AXUDP: the other station's address "host:port".
fn axudp_text(a: &AxudpSettings) -> String {
    let address = devices::tnc::tcp_address(&a.host, a.remote_port.clamp(1, 65535) as u16);
    if address.is_empty() { "-".into() } else { address }
}

/// The parameters of the node: its callsign with the SSIDs, "DB0ABC-0..3".
fn node_text(n: &NodeSettings) -> String {
    match &n.calls()[..] {
        [] => "-".into(),
        [one] => one.to_string(),
        [first, .., last] => format!("{first}..{}", last.ssid().unwrap_or(0)),
    }
}

fn hostmode_text(h: &HostmodeSerialSettings) -> String {
    format!("{}, {}", h.port, h.baudrate)
}

/// The ports the hostmode dialog offers: COM1..COM255 for a core on Windows, the serial
/// ports of the core's computer elsewhere (USB adapters included), the port of the settings
/// always.
fn hostmode_ports(h: &HostmodeSerialSettings, hardware: &Hardware) -> (Vec<String>, Option<usize>) {
    let windows = core_on_windows(hardware);
    if windows && let Some(n) = crate::setup::com_number(&h.port) {
        let ports = (1..=255).map(|n| format!("COM{n}")).collect();
        return (ports, (1..=255).contains(&n).then(|| n as usize - 1));
    }
    let mut ports = hardware.serial_ports.clone();
    let current = crate::setup::hostmode_port_on(h, windows);
    if !ports.contains(&current) {
        ports.insert(0, current.clone());
    }
    let index = ports.iter().position(|p| *p == current);
    (ports, index)
}

/// The port chosen in the hostmode dialog into the settings: "COMn" with the number as
/// written by Windows (a core on Windows), other names as they are.
fn set_hostmode_port(h: &mut HostmodeSerialSettings, name: &str, hardware: &Hardware) {
    let windows = core_on_windows(hardware);
    // the unchanged port stays as it is stored (a COM number shown by its name elsewhere)
    if name == crate::setup::hostmode_port_on(h, windows) {
        return;
    }
    match crate::setup::com_number(name) {
        Some(n) if windows => h.port = format!("COM{n}"),
        _ if name.is_empty() => {}
        _ => h.port = name.to_string(),
    }
}

/// A frame below this level (dB) is too quiet for the sound card's resolution and noise.
const TOO_LOW: i8 = -30;

/// The page Reception of the soundmodem dialog: `stats` as the core told them last; None
/// while the device does not run.
pub fn show_signal(form: &mut Control, stats: Option<&SignalStats>) {
    use crate::forms::soundmodem_device::{CLIPPED_COLOR, LEVEL_COLOR, LEVEL_MIN};
    use i18n::form::soundmodem_device as t;
    let level = stats.map_or(LEVEL_MIN, |s| i64::from(s.level).max(LEVEL_MIN));
    let clipped = stats.is_some_and(|s| s.clipped);
    if let Some(Kind::Gauge(g)) = form.find_mut(soundmodem::SIGNAL_LEVEL).map(|c| &mut c.kind) {
        g.progress = level;
        g.fore = if clipped { CLIPPED_COLOR } else { LEVEL_COLOR };
    }
    // the last frame says whether the level is right; before it the signal on the channel
    let state = stats.and_then(|s| {
        let of = |level: i8| if level < TOO_LOW { t::SIGNAL_TOO_LOW } else { t::SIGNAL_GOOD };
        match &s.last {
            _ if s.clipped => Some(t::SIGNAL_CLIPPED),
            Some(f) if f.clipped => Some(t::SIGNAL_CLIPPED),
            Some(f) => Some(of(f.level)),
            None => s.dcd.then(|| of(s.level)),
        }
    });
    let state = match (stats, state) {
        (None, _) => i18n::tr!(t::SIGNAL_OFF),
        (_, Some(s)) => i18n::tr!(s),
        _ => "-",
    };
    let number = |f: fn(&SignalStats) -> u32| stats.map_or("-".into(), |s| f(s).to_string());
    let channel = stats.map(|s| if s.dcd { t::SIGNAL_BUSY } else { t::SIGNAL_FREE });
    let last = stats.and_then(|s| s.last.as_ref());
    let corrected = last.filter(|f| f.corrected > 0);
    let values = [
        (soundmodem::SIGNAL_DB, stats.map_or("-".into(), |s| format!("{} dB", s.level))),
        (soundmodem::SIGNAL_STATE, state.to_string()),
        (soundmodem::SIGNAL_CHANNEL, channel.map_or("-", |c| i18n::tr!(c)).to_string()),
        (soundmodem::SIGNAL_FRAMES, number(|s| s.frames)),
        (soundmodem::SIGNAL_CORRECTED, number(|s| s.corrected)),
        (soundmodem::SIGNAL_DAMAGED, number(|s| s.damaged)),
        (
            soundmodem::SIGNAL_LAST,
            last.map_or("-".into(), |f| {
                i18n::tr!(t::SIGNAL_LAST, &f.from, f.level, format!("{} %", f.quality))
            }),
        ),
        (
            soundmodem::SIGNAL_LAST_CORRECTED,
            corrected.map_or(String::new(), |f| i18n::tr!(t::SIGNAL_LAST_CORRECTED, f.corrected)),
        ),
    ];
    for (name, text) in values {
        set_caption(form, name, &text);
    }
}

impl DevicePage {
    pub fn new(devices: &[Device], ctx: DeviceContext) -> DevicePage {
        let mut page = DevicePage {
            entries: Vec::new(),
            deleted: Vec::new(),
            next_port: ctx.next_port,
            views: ctx.views,
            hardware: ctx.hardware,
            unknown: ctx.unknown,
        };
        for (i, d) in devices.iter().enumerate() {
            let port = ctx.ports.get(i).copied();
            let mut e = Entry {
                device: d.clone(),
                applied: Some(d.kind.clone()),
                port,
                started: port.is_some() && !d.disabled,
                changed: false,
                param_text: String::new(),
            };
            e.param_text = page.applied_text(&e);
            page.entries.push(e);
        }
        page
    }

    fn view(&self, e: &Entry) -> Option<&PortView> {
        e.port.and_then(|p| self.views.get(&p))
    }

    fn status(&self, e: &Entry) -> Option<DeviceStatus> {
        self.view(e).and_then(|v| v.status)
    }

    /// The status column: "Deaktiviert" for a device switched off and not running,
    /// "Inaktiv" for one that has not run.
    fn status_text(&self, e: &Entry) -> String {
        // after "Disabled" and "Ready" an AXUDP device's name as set now (a new name needs no
        // restart)
        let named = |status: &str| match &e.device.kind {
            DeviceKind::Axudp(a) if !a.name.trim().is_empty() => {
                format!("{status} - {}", a.name.trim())
            }
            _ => status.to_string(),
        };
        if e.device.disabled && !e.started {
            return named(i18n::device::STATUS_DISABLED.text());
        }
        if matches!(e.device.kind, DeviceKind::Axudp(_))
            && self.status(e) == Some(DeviceStatus::Ready)
        {
            return named(DeviceStatus::Ready.text());
        }
        match self.view(e) {
            Some(v) if !v.text.is_empty() => v.text.clone(),
            Some(PortView { status: Some(s), .. }) => s.text().to_string(),
            _ => DeviceStatus::Inactive.text().to_string(),
        }
    }

    /// The parameters of a device that has been started: the TNC's port, the hostmode
    /// TNC's port unless it is inactive.
    fn applied_text(&self, e: &Entry) -> String {
        match &e.device.kind {
            DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) => tnc_text(t),
            DeviceKind::Aatis(t) => aatis_text(t),
            DeviceKind::Pr430(p) => pr430_text(p),
            DeviceKind::Direwolf(d) => direwolf_text(d),
            DeviceKind::Agwpe(a) => agwpe_text(a),
            DeviceKind::HostmodeSerial(h) => self.hostmode_param_text(e, h),
            DeviceKind::Soundmodem(s) => soundmodem_text(s),
            DeviceKind::Axudp(a) => axudp_text(a),
            DeviceKind::Node(n) => node_text(n),
            DeviceKind::Flexnet => String::new(),
        }
    }

    /// The parameters of a hostmode device: its port, "-" while it is inactive.
    fn hostmode_param_text(&self, e: &Entry, h: &HostmodeSerialSettings) -> String {
        if e.changed || (e.device.disabled && !e.started) {
            return hostmode_text(h);
        }
        let shown = match &e.applied {
            Some(DeviceKind::HostmodeSerial(a)) => a,
            _ => h,
        };
        let status = self.status(e);
        if status == Some(DeviceStatus::Inactive) || (status.is_none() && e.port.is_none()) {
            "-".into()
        } else {
            hostmode_text(shown)
        }
    }

    /// The status column of the list: a soundmodem that runs says how it receives instead of
    /// repeating its parameters.
    fn status_cell(&self, e: &Entry) -> String {
        let view = self.view(e).filter(|v| e.started && v.status == Some(DeviceStatus::Ready));
        match view.and_then(|v| v.signal.as_ref()) {
            Some(s) => {
                let signal = i18n::tr!(i18n::device::SIGNAL, s.level, s.frames, s.damaged);
                format!("{} - {signal}", DeviceStatus::Ready.text())
            }
            None => self.status_text(e),
        }
    }

    /// The row of a device; its check box is ticked while the device is not disabled.
    fn row(&self, e: &Entry) -> Row {
        let mut row = Row::new([
            DeviceClass::of(&e.device.kind).name().to_string(),
            e.param_text.clone(),
            self.status_cell(e),
        ]);
        row.check = RowCheck::checked(!e.device.disabled);
        row
    }

    /// The check boxes of the list into the devices: a device whose box is cleared is
    /// disabled (it stops when the page is applied), one whose box is ticked is enabled.
    pub fn checks_changed(&mut self, page: &Control) {
        let Some(lv) = page.find_list(LIST) else { return };
        for (e, row) in self.entries.iter_mut().zip(&lv.rows) {
            e.device.disabled = !row.check.is_checked();
        }
    }

    /// The devices listed, the first selected.
    pub fn fill(&self, page: &mut Control) {
        let rows: Vec<Row> = self.entries.iter().map(|e| self.row(e)).collect();
        if let Some(lv) = page.find_list_mut(LIST) {
            lv.rows = rows;
            let first = (!lv.rows.is_empty()).then_some(0);
            lists::select_row(lv, first);
            lv.focus = first;
        }
        self.update_menu(page);
    }

    /// The core's port of the selected device if it can calibrate (6PACK, PR430) and runs.
    pub fn calibrating(&self, page: &Control) -> Option<PortId> {
        let e = self.entries.get(Self::selected(page)?)?;
        let can = matches!(e.device.kind, DeviceKind::Sixpack(_) | DeviceKind::Pr430(_));
        e.port.filter(|_| e.started && can)
    }

    /// The context menu of the list calibrates: its items are there while such a device is
    /// selected only (without items it does not open).
    pub fn update_menu(&self, page: &mut Control) {
        let on = self.calibrating(page).is_some();
        if let Some(lv) = page.find_mut(LIST) {
            for item in lv.menus.iter_mut().flat_map(|m| m.items.iter_mut()) {
                item.visible = on;
            }
        }
    }

    fn refresh(&self, page: &mut Control, i: usize) {
        let row = self.entries.get(i).map(|e| self.row(e));
        if let (Some(row), Some(lv)) = (row, page.find_list_mut(LIST))
            && let Some(r) = lv.rows.get_mut(i)
        {
            r.cells = row.cells;
        }
    }

    fn selected(page: &Control) -> Option<usize> {
        page.find_list(LIST).and_then(lists::selected_row)
    }

    fn select(&self, page: &mut Control, i: Option<usize>) {
        if let Some(lv) = page.find_list_mut(LIST) {
            lists::select_row(lv, i);
            lv.focus = i;
        }
        self.update_menu(page);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The settings of the devices in the order of the page (what applying stores).
    pub fn devices(&self) -> Vec<Device> {
        self.entries.iter().map(|e| e.device.clone()).collect()
    }

    /// The core's port of each device (after applying all have one).
    pub fn ports(&self) -> Vec<Option<PortId>> {
        self.entries.iter().map(|e| e.port).collect()
    }

    pub fn next_port(&self) -> PortId {
        self.next_port
    }

    /// "Hinzufügen" clicked: the message when there are as many devices as can be,
    /// else the dialog with the kinds of device.
    pub fn add_clicked(
        &self,
        load: &dyn Fn(&str) -> Option<Control>,
        fonts: &Fonts,
    ) -> Option<(DeviceModal, Control)> {
        if self.entries.len() >= MAX_DEVICES {
            let form = load(msg_box::FORM)?;
            let text = i18n::tr!(i18n::devices::TOO_MANY_DEVICES, MAX_DEVICES);
            let form = message_box(form, "Paxon", &text, &[MsgButton::Ok], fonts);
            return Some((DeviceModal::Message, form));
        }
        let system = core_system(&self.hardware);
        let classes: Vec<DeviceClass> =
            DeviceClass::ALL.into_iter().filter(|c| c.offered(system, &self.unknown)).collect();
        let names: Vec<&str> = classes.iter().map(|c| c.name()).collect();
        let mut form = load(add_dev::FORM)?;
        set_items(&mut form, add_dev::KINDS, &names, Some(0));
        Some((DeviceModal::Add(classes), form))
    }

    /// The add dialog closed: the new device appended and selected, and its settings dialog
    /// (FlexNet has nothing to set). A second FlexNet device or node is not added: the message
    /// why (Paxon runs one of each; a removed one still runs until applied).
    pub fn add_closed(
        &mut self,
        page: &mut Control,
        classes: &[DeviceClass],
        dialog: &Control,
        ok: bool,
        load: &dyn Fn(&str) -> Option<Control>,
        fonts: &Fonts,
    ) -> Option<(DeviceModal, Control)> {
        if !ok {
            return None;
        }
        let class = *selected(dialog, add_dev::KINDS).and_then(|i| classes.get(i))?;
        let single = match class {
            DeviceClass::Flexnet => {
                Some((i18n::devices::FLEXNET_EXISTS, i18n::devices::FLEXNET_REMOVED))
            }
            DeviceClass::Node => Some((i18n::devices::NODE_EXISTS, i18n::devices::NODE_REMOVED)),
            _ => None,
        };
        if let Some((exists, removed)) = single {
            let same = |e: &Entry| DeviceClass::of(&e.device.kind) == class;
            let text = if self.entries.iter().any(same) {
                Some(exists.text())
            } else if self.deleted.iter().any(same) {
                Some(removed.text())
            } else {
                None
            };
            if let Some(text) = text {
                let form = load(msg_box::FORM)?;
                let form = message_box(form, "Paxon", text, &[MsgButton::Ok], fonts);
                return Some((DeviceModal::Message, form));
            }
        }
        let e = Entry {
            device: Device::new(class.new_device()),
            applied: None,
            port: None,
            started: false,
            changed: false,
            param_text: String::new(),
        };
        self.entries.push(e);
        self.number_soundmodem(self.entries.len() - 1);
        let row = self.row(&self.entries[self.entries.len() - 1]);
        if let Some(lv) = page.find_list_mut(LIST) {
            lv.rows.push(row);
        }
        let i = self.entries.len() - 1;
        self.select(page, Some(i));
        settings_of_mut(&mut self.entries[i].device.kind)?;
        self.properties_clicked(page, load)
    }

    /// "Entfernen" clicked: the question for the selected device.
    pub fn remove_clicked(
        &self,
        page: &Control,
        load: &dyn Fn(&str) -> Option<Control>,
        fonts: &Fonts,
    ) -> Option<(DeviceModal, Control)> {
        let i = Self::selected(page)?;
        let form = load(msg_box::FORM)?;
        let form = message_box(
            form,
            i18n::devices::REMOVE_DEVICE_CAPTION.text(),
            i18n::devices::REMOVE_DEVICE.text(),
            &[MsgButton::Yes, MsgButton::No],
            fonts,
        );
        Some((DeviceModal::Remove(i), form))
    }

    /// The question answered: an added device is dropped, another one ends when
    /// the page is applied; the next device (else the previous one) is selected.
    pub fn remove_closed(&mut self, page: &mut Control, i: usize, result: DialogResult) {
        if result != DialogResult::Yes || i >= self.entries.len() {
            return;
        }
        let e = self.entries.remove(i);
        if e.started {
            self.deleted.push(e);
        }
        let n = self.entries.len();
        if let Some(lv) = page.find_list_mut(LIST)
            && i < lv.rows.len()
        {
            lv.rows.remove(i);
        }
        let sel = if i < n {
            Some(i)
        } else if i > 0 {
            Some(i - 1)
        } else {
            None
        };
        self.select(page, sel);
    }

    /// The selected device one place up or down.
    pub fn move_selected(&mut self, page: &mut Control, up: bool) {
        let Some(i) = Self::selected(page) else {
            return;
        };
        let j = if up {
            if i == 0 {
                return;
            }
            i - 1
        } else {
            if i + 1 >= self.entries.len() {
                return;
            }
            i + 1
        };
        self.entries.swap(i, j);
        if let Some(lv) = page.find_list_mut(LIST)
            && j < lv.rows.len()
            && i < lv.rows.len()
        {
            lv.rows.swap(i, j);
        }
        self.select(page, Some(j));
    }

    /// The settings dialog of the selected device, filled with its settings.
    pub fn properties_clicked(
        &self,
        page: &Control,
        load: &dyn Fn(&str) -> Option<Control>,
    ) -> Option<(DeviceModal, Control)> {
        let i = Self::selected(page)?;
        let e = self.entries.get(i)?;
        let class = DeviceClass::of(&e.device.kind);
        let mut form = load(class.form())?;
        let shown = Shown {
            class,
            status: self.status_text(e),
            state: self.status(e),
            view: self.view(e),
            hardware: &self.hardware,
            channels: self.node_channels(),
        };
        dialog_of(&e.device.kind).show(&mut form, &shown);
        Some((DeviceModal::Properties(i), form))
    }

    /// The channels the node can work on, with the number the monitor shows for each.
    fn node_channels(&self) -> Vec<(usize, paxcore::PortInfo)> {
        let info = |e: &Entry| crate::setup::device_spec(&e.device.kind).map(|s| s.info());
        let all = self.entries.iter().enumerate();
        all.filter_map(|(i, e)| Some((i, info(e)?))).collect()
    }

    /// The port of the soundmodem in row `i` if it runs in the core.
    pub fn soundmodem_port(&self, i: usize) -> Option<PortId> {
        let e = self.entries.get(i)?;
        let applied = matches!(e.applied, Some(DeviceKind::Soundmodem(_)));
        e.port.filter(|_| e.started && applied)
    }

    /// The ports of the soundmodems that run.
    pub fn soundmodems(&self) -> Vec<PortId> {
        let ready = |i: &usize| self.status(&self.entries[*i]) == Some(DeviceStatus::Ready);
        (0..self.entries.len()).filter(ready).filter_map(|i| self.soundmodem_port(i)).collect()
    }

    /// The devices of the computer of the core: the device dialogs opened from now on list
    /// them.
    pub fn set_hardware(&mut self, hardware: Hardware) {
        self.hardware = hardware;
    }

    /// The settings dialog closed: with OK the values of the dialog, checked and limited,
    /// become the device's new settings, and those of PaxNet name its channel as it is now.
    pub fn properties_closed(&mut self, page: &mut Control, i: usize, dialog: &Control, ok: bool) {
        let Some(e) = self.entries.get_mut(i) else {
            return;
        };
        let class = DeviceClass::of(&e.device.kind);
        // (with the number a soundmodem gets here: its channel is stored by it)
        let info = |kind: &DeviceKind| crate::setup::device_spec(kind).map(|s| s.info());
        let old = info(&e.device.kind);
        if ok && let Some(d) = settings_of_mut(&mut e.device.kind) {
            d.read(dialog, class, &self.hardware);
            e.changed = true;
            self.number_soundmodem(i);
        }
        if let (Some(old), Some(new)) = (old, info(&self.entries[i].device.kind)) {
            let id = old.node_id();
            let shared = self
                .entries
                .iter()
                .any(|e| info(&e.device.kind).is_some_and(|other| other.node_id() == id));
            for e in &mut self.entries {
                if let DeviceKind::Node(n) = &mut e.device.kind {
                    e.changed |= rename_port(n, &old, &new, shared);
                }
            }
        }
        // a hostmode device shows its parameters anew after the dialog
        if let DeviceKind::HostmodeSerial(h) = &self.entries[i].device.kind {
            let h = h.clone();
            let t = self.hostmode_param_text(&self.entries[i], &h);
            self.entries[i].param_text = t;
        }
        self.refresh(page, i);
    }

    /// A soundmodem on the recording device of others gets a number of its own. Those as they
    /// were go first: their radio channels are stored by it.
    fn number_soundmodem(&mut self, i: usize) {
        let (before, rest) = self.entries.split_at_mut(i);
        let Some((this, after)) = rest.split_first_mut() else { return };
        let others = before.iter_mut().chain(after);
        config::number_soundmodems(others.chain([this]).map(|e| &mut e.device.kind));
    }

    /// A port's state changed.
    pub fn port_status(&mut self, page: &mut Control, port: PortId, view: PortView) {
        self.views.insert(port, view);
        for i in 0..self.entries.len() {
            if self.entries[i].port == Some(port) {
                if let DeviceKind::HostmodeSerial(h) = &self.entries[i].device.kind {
                    let h = h.clone();
                    self.entries[i].param_text = self.hostmode_param_text(&self.entries[i], &h);
                }
                self.refresh(page, i);
            }
        }
    }

    /// Applies the page: the removed devices end, then each device takes its settings: one
    /// known not to be ready or whose connection changed starts again, one added starts; otherwise
    /// new links use the new layer 2 parameters and a hostmode TNC gets its new init commands.
    /// A disabled device ends and is not started (it keeps its port number, so that the
    /// numbers of the others stay); one enabled again starts. All ends come before the starts,
    /// so that a device that takes over the serial port of a disabled one finds it closed.
    /// Returns what the core is to do; `devices()` and `ports()` give the settings and ports in
    /// the new order.
    pub fn apply(&mut self, page: &mut Control) -> Vec<DeviceOp> {
        self.checks_changed(page);
        let mut ends = Vec::new();
        let mut ops = Vec::new();
        for e in self.deleted.drain(..) {
            if let Some(port) = e.port.filter(|_| e.started) {
                ends.push(DeviceOp::Remove { port });
            }
        }
        for i in 0..self.entries.len() {
            let status = self.status(&self.entries[i]);
            let e = &mut self.entries[i];
            let port = match e.port {
                Some(p) => p,
                None => {
                    let p = self.next_port;
                    self.next_port.0 += 1;
                    e.port = Some(p);
                    p
                }
            };
            let was_started = std::mem::replace(&mut e.started, !e.device.disabled);
            if e.device.disabled || !was_started {
                if was_started {
                    ends.push(DeviceOp::Remove { port });
                    self.views.remove(&port);
                } else if !e.device.disabled {
                    ops.push(DeviceOp::Start { port, index: i });
                }
                e.applied = Some(e.device.kind.clone());
                e.changed = false;
                continue;
            }
            let old = e.applied.clone().unwrap_or_else(|| e.device.kind.clone());
            let new = &e.device.kind;
            // (one whose state is not known runs as far as this window can tell: its
            // connections must not end because of a setting elsewhere)
            let restart = match status {
                Some(DeviceStatus::Ready) => e.changed && needs_restart(&old, new),
                Some(_) => true,
                None => e.changed,
            };
            if restart {
                ends.push(DeviceOp::Remove { port });
                ops.push(DeviceOp::Start { port, index: i });
            } else if e.changed {
                match (&old, new) {
                    (DeviceKind::HostmodeSerial(a), DeviceKind::HostmodeSerial(b)) => {
                        if a.init != b.init {
                            ops.push(DeviceOp::SetInit { port, lines: b.init.clone() });
                        }
                        if a.deinit != b.deinit {
                            ops.push(DeviceOp::SetDeinit { port, lines: b.deinit.clone() });
                        }
                    }
                    // the core gives its node the new settings, the visitors stay
                    (DeviceKind::Node(_), _) => ops.push(DeviceOp::Start { port, index: i }),
                    _ => {
                        if let (DeviceKind::Axudp(a), DeviceKind::Axudp(b)) = (&old, new)
                            && a.keepalive != b.keepalive
                        {
                            ops.push(DeviceOp::SetKeepalive { port, seconds: b.keepalive });
                        }
                        if let (Some(a), Some(b)) = (ax25_text(&old), ax25_text(new))
                            && a != b
                            && let Some(params) = crate::setup::ax25_params(new)
                        {
                            ops.push(DeviceOp::SetParams { port, params });
                        }
                    }
                }
            }
            e.applied = Some(e.device.kind.clone());
            e.changed = false;
        }
        ends.append(&mut ops);
        let ops = ends;
        for i in 0..self.entries.len() {
            // a device that starts is no longer inactive
            if let Some(p) = self.entries[i].port
                && ops.contains(&DeviceOp::Start { port: p, index: i })
            {
                let v = self.views.entry(p).or_default();
                v.status = Some(DeviceStatus::Init);
                v.text = DeviceStatus::Init.text().to_string();
            }
            self.entries[i].param_text = self.applied_text(&self.entries[i]);
            self.refresh(page, i);
        }
        self.update_menu(page);
        ops
    }
}

/// What the settings dialog of a device shows besides its settings.
struct Shown<'a> {
    class: DeviceClass,
    /// The device's state as the list shows it.
    status: String,
    state: Option<DeviceStatus>,
    view: Option<&'a PortView>,
    /// The devices of the computer of the core the lists offer.
    hardware: &'a Hardware,
    /// The channels the node can work on ([`DevicePage::node_channels`]).
    channels: Vec<(usize, paxcore::PortInfo)>,
}

/// The settings dialog of a kind of device (the form of `DeviceClass::form`).
trait DeviceDialog {
    /// Puts the settings into the dialog.
    fn show(&self, form: &mut Control, shown: &Shown);
    /// Takes the values of the dialog of a device of `class`, checked and limited.
    fn read(&mut self, _dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {}
}

/// The FlexNet kernel: its version and radio ports, nothing to set.
struct FlexnetDialog;

/// The dialog of the device `kind`.
fn dialog_of(kind: &DeviceKind) -> &dyn DeviceDialog {
    match kind {
        DeviceKind::Axudp(a) => a,
        DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Aatis(t) => t,
        DeviceKind::Pr430(p) => p,
        DeviceKind::Direwolf(d) => d,
        DeviceKind::Agwpe(a) => a,
        DeviceKind::HostmodeSerial(h) => h,
        DeviceKind::Soundmodem(s) => s,
        DeviceKind::Flexnet => &FlexnetDialog,
        DeviceKind::Node(n) => n,
    }
}

/// The dialog of the device `kind` to read its settings from; none for a kind without
/// settings.
fn settings_of_mut(kind: &mut DeviceKind) -> Option<&mut dyn DeviceDialog> {
    match kind {
        DeviceKind::Axudp(a) => Some(a),
        DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Aatis(t) => Some(t),
        DeviceKind::Pr430(p) => Some(p),
        DeviceKind::Direwolf(d) => Some(d),
        DeviceKind::Agwpe(a) => Some(a),
        DeviceKind::HostmodeSerial(h) => Some(h),
        DeviceKind::Soundmodem(s) => Some(s),
        DeviceKind::Flexnet => None,
        DeviceKind::Node(n) => Some(n),
    }
}

impl DeviceDialog for AxudpSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, axudp::STATUS, &shown.status);
        set_text(form, axudp::HOST, &self.host);
        set_text(form, axudp::NAME, &self.name);
        set_text(form, axudp::REMOTE_PORT, &self.remote_port.to_string());
        set_text(form, axudp::LOCAL_PORT, &self.local_port.to_string());
        set_text(form, axudp::KEEPALIVE, &self.keepalive.to_string());
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.host = text(dialog, axudp::HOST).unwrap_or_default().trim().to_string();
        self.name = text(dialog, axudp::NAME).unwrap_or_default().trim().to_string();
        // every number as `read_number`: the old value for none, else limited
        let port = |name: &str, old: u32| read_number(dialog, name, old as i64, 1, 65535) as u32;
        self.remote_port = port(axudp::REMOTE_PORT, self.remote_port);
        self.local_port = port(axudp::LOCAL_PORT, self.local_port);
        let max = devices::axudp::MAX_KEEPALIVE as i64;
        self.keepalive =
            read_number(dialog, axudp::KEEPALIVE, self.keepalive as i64, 0, max) as u32;
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

/// The number of a 6PACK TNC in its ring at most (stored as the KISS port).
const MAX_SIXPACK_TNC: i64 = devices::sixpack::MAX_TNCS as i64 - 1;

/// The checksums of a KISS TNC as the dialog names them, in the order of
/// [`KissChecksum::ALL`].
fn checksum_names() -> [&'static str; 3] {
    [i18n::form::tnc_device::CHECKSUM_NONE.text(), "SMACK", "RMNC/FlexNet"]
}

/// The TNCs whose lines for the way into KISS the dialog knows ([`kiss_template`]).
const KISS_TEMPLATES: [&str; 4] =
    ["TNC2 (TAPR)", "TNC2 (TheFirmware)", "Kenwood TH-D72, TM-D710", "Kenwood TH-D74, TH-D75"];

/// The rates on the air the templates of the radios offer.
const KISS_AIR_RATES: [&str; 2] = ["1200", "9600"];

/// Whether the template sets the data band and the rate on the air (a radio with a TNC).
fn template_has_radio(template: usize) -> bool {
    template >= 2
}

/// The lines that switch the TNC of the template into KISS, on data band `band` (0: A, 1: B)
/// and with 9600 bit/s on the air if `fast`; from the manuals of the makers. An empty line is
/// a pause.
fn kiss_template(template: usize, band: usize, fast: bool) -> Vec<String> {
    let lines: Vec<String> = match template {
        0 => vec!["KISS ON".into(), "RESTART".into()],
        1 => vec!["^$1B@K".into()],
        // into the packet mode of the radio, whose TNC then starts
        2 => vec![
            format!("TN 2,{band}"),
            String::new(),
            String::new(),
            format!("HB {}", if fast { 9600 } else { 1200 }),
            "KISS ON".into(),
            "RESTART".into(),
        ],
        // into KISS at once; then the rate with the KISS command SetHardware
        _ => vec![
            format!("TN 2,{band}"),
            format!("^$C0^$06^${}^$C0", if fast { "26" } else { "23" }),
        ],
    };
    lines
}

/// The template chosen in the TNC dialog has changed: band and rate are for radios only.
pub fn kiss_template_changed(dialog: &mut Control) {
    let radio = selected(dialog, tnc::TEMPLATE).is_some_and(template_has_radio);
    for name in [tnc::DATA_BAND_LABEL, tnc::DATA_BAND, tnc::AIR_RATE_LABEL, tnc::AIR_RATE] {
        set_enabled(dialog, name, radio);
    }
}

/// The lines of the template chosen in the TNC dialog go into it.
pub fn fill_in_kiss_template(dialog: &mut Control) {
    let Some(template) = selected(dialog, tnc::TEMPLATE) else { return };
    let band = selected(dialog, tnc::DATA_BAND).unwrap_or(0);
    let fast = selected(dialog, tnc::AIR_RATE) == Some(1);
    set_memo_lines(dialog, tnc::KISS_INIT, &kiss_template(template, band, fast));
    set_checked(dialog, tnc::KISS_LEAVE, true);
    set_memo_lines(dialog, tnc::KISS_EXIT, &[]);
}

/// The page of the lines into KISS and out of it is for a KISS TNC on a serial port only.
fn hide_kiss_page(form: &mut Control) {
    if let Some(Kind::TabPage(p)) = form.find_mut(tnc::KISS_PAGE).map(|c| &mut c.kind) {
        p.tab_visible = false;
    }
}

/// The TNC dialog named after the kind of device, with its status.
fn show_tnc_heading(form: &mut Control, shown: &Shown) {
    let name = shown.class.name();
    let caption = form.caption().replacen("TNC", name, 1);
    form.set_caption(&caption);
    set_caption(form, tnc::DEVICE_PAGE, name);
    set_caption(form, tnc::STATUS, &shown.status);
}

impl DeviceDialog for TncSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        let kiss = shown.class == DeviceClass::Kiss;
        let sixpack = shown.class == DeviceClass::Sixpack;
        let aatis = shown.class == DeviceClass::Aatis;
        show_tnc_heading(form, shown);
        if aatis {
            // the modems on the USB, and the modes instead of baud rates
            use i18n::form::tnc_device as t;
            set_caption(form, tnc::PORT_LABEL, i18n::tr!(t::MODEM_LABEL));
            set_caption(form, tnc::BAUD_RATE_LABEL, i18n::tr!(t::MODE_LABEL));
            set_items(form, tnc::PORT, &shown.hardware.modems, None);
            let modes: Vec<String> =
                devices::aatis::MODES.iter().map(|&m| devices::aatis::mode_name(m)).collect();
            let mode = devices::aatis::MODES.iter().position(|&m| m == self.baudrate);
            set_items(form, tnc::BAUD_RATE, &modes, mode.or(Some(0)));
        } else {
            let ports = &shown.hardware.serial_ports;
            set_items(form, tnc::PORT, ports, None);
            let bauds: Vec<String> = TNC_BAUDRATES.iter().map(u32::to_string).collect();
            set_items(form, tnc::BAUD_RATE, &bauds, None);
            set_text(form, tnc::BAUD_RATE, &self.baudrate.to_string());
        }
        set_text(form, tnc::PORT, &self.port);
        set_checked(form, tnc::RTS_CTS, self.rts_cts);
        set_text(form, tnc::TX_DELAY, &self.tx_delay.to_string());
        set_text(form, tnc::PERSIST, &self.persistence.to_string());
        set_text(form, tnc::SLOT_TIME, &self.slot_time.to_string());
        set_text(form, tnc::TX_TAIL, &self.tx_tail.to_string());
        set_checked(form, tnc::FULL_DUPLEX, self.full_duplex);
        set_text(form, tnc::KISS_PORT, &self.kiss_port.to_string());
        set_checked(form, tnc::SEND_PARAMS, self.send_params);
        // TX tail and sending the parameters are KISS only; the KISS port is the number of the
        // TNC in the ring for 6PACK
        for c in
            [tnc::TX_TAIL_LABEL, tnc::TX_TAIL, tnc::SEND_PARAMS, tnc::CHECKSUM_LABEL, tnc::CHECKSUM]
        {
            set_visible(form, c, kiss);
        }
        let checksum = KissChecksum::ALL.iter().position(|&c| c == self.kiss_checksum);
        set_items(form, tnc::CHECKSUM, &checksum_names(), checksum);
        if kiss {
            set_items(form, tnc::TEMPLATE, &KISS_TEMPLATES, Some(0));
            set_items(form, tnc::DATA_BAND, &["A", "B"], Some(0));
            set_items(form, tnc::AIR_RATE, &KISS_AIR_RATES, Some(0));
            kiss_template_changed(form);
            set_memo_lines(form, tnc::KISS_INIT, &self.kiss_init);
            set_checked(form, tnc::KISS_LEAVE, self.kiss_leave);
            set_memo_lines(form, tnc::KISS_EXIT, &self.kiss_exit);
        } else {
            hide_kiss_page(form);
        }
        for c in [tnc::KISS_PORT_LABEL, tnc::KISS_PORT] {
            set_visible(form, c, kiss || sixpack);
        }
        if sixpack {
            use i18n::form::tnc_device as t;
            set_caption(form, tnc::KISS_PORT_LABEL, i18n::tr!(t::TNC_NUMBER_LABEL));
        }
        // the modem has no handshake lines
        set_visible(form, tnc::RTS_CTS, !aatis);
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, class: DeviceClass, _hardware: &Hardware) {
        if class == DeviceClass::Aatis {
            self.port = combo_text(dialog, tnc::PORT).trim().to_string();
            let mode = devices::aatis::mode_of_name(&combo_text(dialog, tnc::BAUD_RATE));
            self.baudrate = mode.unwrap_or(self.baudrate);
        } else {
            self.port = devices::tnc::normalize_port_name(&combo_text(dialog, tnc::PORT));
            self.baudrate = parse_clamped(
                &combo_text(dialog, tnc::BAUD_RATE),
                self.baudrate as i64,
                50,
                4_000_000,
            ) as u32;
        }
        self.rts_cts = checked(dialog, tnc::RTS_CTS).unwrap_or(self.rts_cts);
        let byte = |name: &str, old: u32| read_number(dialog, name, old as i64, 0, 255) as u32;
        self.tx_delay = byte(tnc::TX_DELAY, self.tx_delay);
        self.persistence = byte(tnc::PERSIST, self.persistence);
        self.slot_time = byte(tnc::SLOT_TIME, self.slot_time);
        self.tx_tail = byte(tnc::TX_TAIL, self.tx_tail);
        self.full_duplex = checked(dialog, tnc::FULL_DUPLEX).unwrap_or(self.full_duplex);
        let max = if class == DeviceClass::Sixpack { MAX_SIXPACK_TNC } else { 15 };
        self.kiss_port = read_number(dialog, tnc::KISS_PORT, self.kiss_port as i64, 0, max) as u32;
        let checksum = selected(dialog, tnc::CHECKSUM).and_then(|i| KissChecksum::ALL.get(i));
        // (the high ports have none)
        self.kiss_checksum =
            checksum.copied().unwrap_or(self.kiss_checksum).for_port(self.kiss_port);
        if class == DeviceClass::Kiss {
            self.kiss_init = memo_lines(dialog, tnc::KISS_INIT);
            self.kiss_leave = checked(dialog, tnc::KISS_LEAVE).unwrap_or(self.kiss_leave);
            self.kiss_exit = memo_lines(dialog, tnc::KISS_EXIT);
        }
        self.send_params = checked(dialog, tnc::SEND_PARAMS).unwrap_or(self.send_params);
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

impl DeviceDialog for Pr430Settings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        use i18n::form::pr430_device as t;
        set_caption(form, pr430_form::STATUS, &shown.status);
        let ports = &shown.hardware.serial_ports;
        set_items(form, pr430_form::PORT, ports, None);
        set_text(form, pr430_form::PORT, &self.port);
        set_text(form, pr430_form::FREQUENCY, &mhz_text(self.frequency));
        set_text(form, pr430_form::TX_DELAY, &self.tx_delay.to_string());
        set_text(form, pr430_form::PERSIST, &self.persistence.to_string());
        set_text(form, pr430_form::SLOT_TIME, &self.slot_time.to_string());
        let shifts = shift_values(self.shift);
        let names: Vec<String> = shifts.iter().map(|&s| shift_text(s)).collect();
        set_items(form, pr430_form::SHIFT, &names, shifts.iter().position(|&s| s == self.shift));
        let modes = [t::UNCHANGED.text(), pr430::Mode::Fsk.name(), pr430::Mode::Afsk.name()];
        set_items(form, pr430_form::MODE, &modes, Some(self.mode.min(2) as usize));
        let powers = [
            t::UNCHANGED.text(),
            t::POWER_LOW.text(),
            t::POWER_MEDIUM.text(),
            t::POWER_HIGH.text(),
        ];
        set_items(form, pr430_form::POWER, &powers, Some(self.power.min(3) as usize));
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.port = devices::tnc::normalize_port_name(&combo_text(dialog, pr430_form::PORT));
        if let Some(hz) = parse_mhz(&text(dialog, pr430_form::FREQUENCY).unwrap_or_default()) {
            self.frequency = hz;
        }
        let byte = |name: &str, old: u32| read_number(dialog, name, old as i64, 0, 255) as u32;
        self.tx_delay = byte(pr430_form::TX_DELAY, self.tx_delay);
        self.persistence = byte(pr430_form::PERSIST, self.persistence);
        self.slot_time = byte(pr430_form::SLOT_TIME, self.slot_time);
        let shifts = shift_values(self.shift);
        if let Some(&s) = selected(dialog, pr430_form::SHIFT).and_then(|i| shifts.get(i)) {
            self.shift = s;
        }
        if let Some(m) = selected(dialog, pr430_form::MODE).filter(|&m| m <= 2) {
            self.mode = m as u32;
        }
        if let Some(p) = selected(dialog, pr430_form::POWER).filter(|&p| p <= 3) {
            self.power = p as u32;
        }
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

/// Direwolf in the TNC dialog: its computer and TCP port in place of the serial port and the
/// baud rate, the KISS port is its radio channel; no handshake.
impl DeviceDialog for DirewolfSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        use i18n::form::tnc_device as t;
        show_tnc_heading(form, shown);
        set_caption(form, tnc::PORT_LABEL, i18n::tr!(t::HOST_LABEL));
        set_caption(form, tnc::BAUD_RATE_LABEL, i18n::tr!(t::TCP_PORT_LABEL));
        set_items(form, tnc::PORT, &["localhost"], None);
        set_items(form, tnc::BAUD_RATE, &[config::DIREWOLF_DEFAULT_PORT.to_string()], None);
        set_text(form, tnc::PORT, &self.host);
        set_text(form, tnc::BAUD_RATE, &self.port.to_string());
        set_text(form, tnc::TX_DELAY, &self.tx_delay.to_string());
        set_text(form, tnc::PERSIST, &self.persistence.to_string());
        set_text(form, tnc::SLOT_TIME, &self.slot_time.to_string());
        set_text(form, tnc::TX_TAIL, &self.tx_tail.to_string());
        set_checked(form, tnc::FULL_DUPLEX, self.full_duplex);
        set_text(form, tnc::KISS_PORT, &self.kiss_port.to_string());
        set_checked(form, tnc::SEND_PARAMS, self.send_params);
        hide_kiss_page(form);
        for name in [tnc::RTS_CTS, tnc::CHECKSUM_LABEL, tnc::CHECKSUM] {
            set_visible(form, name, false);
        }
        for name in [
            tnc::START_PROGRAM,
            tnc::PROGRAM_LABEL,
            tnc::PROGRAM,
            tnc::CONFIG_FILE_LABEL,
            tnc::CONFIG_FILE,
        ] {
            set_visible(form, name, true);
        }
        set_checked(form, tnc::START_PROGRAM, self.start);
        set_text(form, tnc::PROGRAM, &self.program);
        set_text(form, tnc::CONFIG_FILE, &self.config_file);
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.host = combo_text(dialog, tnc::PORT).trim().to_string();
        self.start = checked(dialog, tnc::START_PROGRAM).unwrap_or(self.start);
        if let Some(program) = text(dialog, tnc::PROGRAM) {
            self.program = program.trim().to_string();
        }
        if let Some(config) = text(dialog, tnc::CONFIG_FILE) {
            self.config_file = config.trim().to_string();
        }
        let port = combo_text(dialog, tnc::BAUD_RATE);
        self.port = parse_clamped(&port, self.port as i64, 1, 65535) as u32;
        let byte = |name: &str, old: u32| read_number(dialog, name, old as i64, 0, 255) as u32;
        self.tx_delay = byte(tnc::TX_DELAY, self.tx_delay);
        self.persistence = byte(tnc::PERSIST, self.persistence);
        self.slot_time = byte(tnc::SLOT_TIME, self.slot_time);
        self.tx_tail = byte(tnc::TX_TAIL, self.tx_tail);
        self.full_duplex = checked(dialog, tnc::FULL_DUPLEX).unwrap_or(self.full_duplex);
        self.kiss_port = read_number(dialog, tnc::KISS_PORT, self.kiss_port as i64, 0, 15) as u32;
        self.send_params = checked(dialog, tnc::SEND_PARAMS).unwrap_or(self.send_params);
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

impl DeviceDialog for AgwpeSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, agwpe::STATUS, &shown.status);
        set_text(form, agwpe::HOST, &self.host);
        set_text(form, agwpe::TCP_PORT, &self.port.to_string());
        set_text(form, agwpe::RADIO_PORT, &self.radio_port.to_string());
        set_text(form, agwpe::USER, &self.user);
        set_text(form, agwpe::PASSWORD, &self.password);
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.host = text(dialog, agwpe::HOST).unwrap_or_default().trim().to_string();
        self.port = read_number(dialog, agwpe::TCP_PORT, self.port as i64, 1, 65535) as u32;
        let max = config::AGWPE_MAX_RADIO_PORT as i64;
        self.radio_port =
            read_number(dialog, agwpe::RADIO_PORT, self.radio_port as i64, 1, max) as u32;
        self.user = text(dialog, agwpe::USER).unwrap_or_default().trim().to_string();
        // (a password may begin or end with a space)
        self.password = text(dialog, agwpe::PASSWORD).unwrap_or_default();
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

/// A row of the channels of PaxNet behind its columns (number, name, properties): the letters of
/// what is chosen for it, in the order of [`NODE_CHOICES`], ...
const NODE_CHOSEN: usize = 3;
/// ... its radio ID, and what the settings name it by ([`paxcore::PortInfo::node_id`]).
const NODE_RADIO: usize = 4;
const NODE_ID: usize = 5;

/// The choices for a channel of PaxNet: letter, check box, and what the column says while it is
/// (`true`) or is not chosen.
const NODE_CHOICES: [(char, &str, bool, i18n::Id); 4] = {
    use i18n::form::node_device as t;
    [
        ('u', node::USERS, false, t::PORTS_NO_USERS),
        ('f', node::FIND, true, t::PORTS_FIND),
        ('n', node::NETROM, true, t::PORTS_NETROM),
        ('d', node::DAMA, true, t::PORTS_DAMA),
    ]
};

/// The column with the properties for the letters `chosen`.
fn node_properties(chosen: &str) -> String {
    let said = NODE_CHOICES.iter().filter(|(c, _, on, _)| chosen.contains(*c) == *on);
    said.map(|(.., text)| text.text()).collect::<Vec<_>>().join(", ")
}

/// Puts the channels `rows` (radio ID, node ID, whether it is to be in the list) into a list of
/// PaxNet's settings. One that is as it was leaves the list alone; a radio ID alone, which means
/// all channels with it, gives way to the names of the others.
fn put_ports(list: &mut Vec<String>, rows: &[(&String, &String, bool)]) {
    let was: Vec<bool> =
        rows.iter().map(|(radio, id, _)| list.contains(radio) || list.contains(id)).collect();
    for (i, (radio, id, on)) in rows.iter().enumerate() {
        if *on == was[i] {
            continue;
        }
        if list.contains(radio) {
            list.retain(|p| p != *radio);
            for (j, (other, id, _)) in rows.iter().enumerate() {
                if j != i && other == radio && was[j] && !list.contains(id) {
                    list.push((*id).clone());
                }
            }
        }
        list.retain(|p| p != *id);
        if *on {
            list.push((*id).clone());
        }
    }
}

/// The channel of a device was `old` and is `new` now (renamed, another partner or port): the
/// lists of PaxNet's settings that had it have it still. `shared`: another device has the old
/// name too. Whether something changed.
fn rename_port(
    n: &mut NodeSettings,
    old: &paxcore::PortInfo,
    new: &paxcore::PortInfo,
    shared: bool,
) -> bool {
    let (old_id, new_id) = (old.node_id(), new.node_id());
    let mut changed = false;
    if old_id == new_id {
        return changed;
    }
    for list in [
        &mut n.ports_off,
        &mut n.closed_ports,
        &mut n.find_ports,
        &mut n.netrom_ports,
        &mut n.dama_ports,
    ] {
        if !old.is_in(list) {
            continue;
        }
        let before = list.clone();
        if !shared {
            list.retain(|p| *p != old_id);
        }
        // (the radio ID alone means it as well, unless that is another one now)
        if !new.is_in(list) {
            list.push(new_id.clone());
        }
        changed |= *list != before;
    }
    changed
}

/// Another channel of PaxNet selected, or switched on or off: the check boxes below the list
/// show what is chosen for it.
pub fn node_channel_changed(form: &mut Control) {
    let row = form
        .find_list(node::PORTS)
        .and_then(|lv| lv.rows.get(widgets::lists::selected_row(lv)?).cloned());
    let on = row.as_ref().is_some_and(|r| r.check.is_checked());
    let chosen = row.and_then(|r| r.cells.get(NODE_CHOSEN).cloned()).unwrap_or_default();
    for (letter, name, ..) in NODE_CHOICES {
        set_checked(form, name, chosen.contains(letter));
        set_enabled(form, name, on);
    }
}

/// A check box of the channel selected was clicked. False: `name` is another control.
pub fn node_choice_changed(form: &mut Control, name: &str) -> bool {
    if !NODE_CHOICES.iter().any(|(_, n, ..)| *n == name) {
        return false;
    }
    let chosen: String = NODE_CHOICES
        .iter()
        .filter(|(_, n, ..)| checked(form, n) == Some(true))
        .map(|(letter, ..)| *letter)
        .collect();
    if let Some(lv) = form.find_list_mut(node::PORTS)
        && let Some(i) = widgets::lists::selected_row(lv)
    {
        lv.rows[i].cells[2] = node_properties(&chosen);
        lv.rows[i].cells[NODE_CHOSEN] = chosen;
    }
    true
}

impl DeviceDialog for NodeSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, node::STATUS, &shown.status);
        set_text(form, node::CALL, &self.call);
        set_text(form, node::SSID_LOW, &self.ssid_low.to_string());
        set_text(form, node::SSID_HIGH, &self.ssid_high.to_string());
        set_text(form, node::TIMEOUT, &self.timeout.to_string());
        set_text(form, node::CONNECTS, &self.connects.to_string());
        if let Some(lv) = form.find_list_mut(node::PORTS) {
            let row = |(number, info): &(usize, paxcore::PortInfo)| {
                let chosen: String = [
                    ('u', !info.is_in(&self.closed_ports)),
                    ('f', info.is_in(&self.find_ports)),
                    ('n', info.is_in(&self.netrom_ports)),
                    ('d', info.is_in(&self.dama_ports)),
                ]
                .iter()
                .filter(|(_, on)| *on)
                .map(|(letter, _)| *letter)
                .collect();
                let mut row = Row::new([
                    number.to_string(),
                    info.name.clone(),
                    node_properties(&chosen),
                    chosen,
                    info.id.clone(),
                    info.node_id(),
                ]);
                row.check = RowCheck::checked(!info.is_in(&self.ports_off));
                row
            };
            lv.rows = shown.channels.iter().map(row).collect();
            let first = (!lv.rows.is_empty()).then_some(0);
            widgets::lists::select_row(lv, first);
        }
        node_channel_changed(form);
        set_text(form, node::SYSOP_PASSWORD, &self.sysop_password);
        set_text(form, node::ALIAS, &self.alias);
        set_text(form, node::NODES_MINUTES, &self.nodes_minutes.to_string());
        set_text(form, node::HORIZON, &self.horizon.to_string());
        set_memo_lines(form, node::SHARED, &self.shared);
        set_memo_lines(form, node::LINKS, &self.links);
        set_memo_lines(form, node::SEARCH, &self.search);
        for (name, text) in [
            (node::GREETING, &self.greeting),
            (node::INFO, &self.info),
            (node::NEWS, &self.news),
            (node::HELP, &self.help),
        ] {
            set_text(form, name, text);
        }
        set_memo_lines(form, node::BEACONS, &self.beacons);
        set_memo_lines(form, node::BLOCKED, &self.blocked);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.call = text(dialog, node::CALL).unwrap_or_default();
        let ssid = |name: &str, old: u8| read_number(dialog, name, old.into(), 0, 15) as u8;
        self.ssid_low = ssid(node::SSID_LOW, self.ssid_low);
        self.ssid_high = ssid(node::SSID_HIGH, self.ssid_high);
        self.timeout = read_number(dialog, node::TIMEOUT, self.timeout.into(), 0, 1440) as u32;
        self.connects = read_number(dialog, node::CONNECTS, self.connects.into(), 0, 100) as u32;
        // (a channel whose device is gone for now keeps what is set for it)
        let rows = dialog.find_list(node::PORTS).map_or(&[][..], |lv| &lv.rows);
        let listed = |is_in: &dyn Fn(&Row) -> bool| -> Vec<(&String, &String, bool)> {
            let rows = rows.iter().filter(|r| r.cells.len() > NODE_ID);
            rows.map(|r| (&r.cells[NODE_RADIO], &r.cells[NODE_ID], is_in(r))).collect()
        };
        let chosen = |r: &Row, letter: char| r.cells[NODE_CHOSEN].contains(letter);
        put_ports(&mut self.ports_off, &listed(&|r| !r.check.is_checked()));
        put_ports(&mut self.closed_ports, &listed(&|r| !chosen(r, 'u')));
        put_ports(&mut self.find_ports, &listed(&|r| chosen(r, 'f')));
        put_ports(&mut self.netrom_ports, &listed(&|r| chosen(r, 'n')));
        put_ports(&mut self.dama_ports, &listed(&|r| chosen(r, 'd')));
        // (a password may begin or end with a space)
        self.sysop_password = text(dialog, node::SYSOP_PASSWORD).unwrap_or_default();
        self.alias = text(dialog, node::ALIAS).unwrap_or_default();
        self.nodes_minutes =
            read_number(dialog, node::NODES_MINUTES, self.nodes_minutes.into(), 0, 1440) as u32;
        let (min, max) = config::NODE_HORIZON;
        self.horizon =
            read_number(dialog, node::HORIZON, self.horizon.into(), min.into(), max.into()) as u32;
        self.shared = memo_lines(dialog, node::SHARED);
        self.links = memo_lines(dialog, node::LINKS);
        self.search = memo_lines(dialog, node::SEARCH);
        let text = |name: &str| memo_lines(dialog, name).join("\n");
        self.greeting = text(node::GREETING);
        self.info = text(node::INFO);
        self.news = text(node::NEWS);
        self.help = text(node::HELP);
        self.beacons = memo_lines(dialog, node::BEACONS);
        self.blocked = memo_lines(dialog, node::BLOCKED);
        self.normalize();
    }
}

/// The ways of keying the transmitter, in the order of the PTT list.
const PTT_METHODS: [config::PttMethod; 4] = [
    config::PttMethod::None,
    config::PttMethod::Rts,
    config::PttMethod::Dtr,
    config::PttMethod::Cm108,
];

/// The PTT list: "none", then the kinds by their names; with CI-V behind them only for a core
/// that keys that way (`civ`).
fn ptt_names(civ: bool) -> Vec<String> {
    use i18n::form::soundmodem_device as t;
    let mut names = vec![i18n::tr!(t::PTT_NONE).to_string()];
    names.extend(["RTS", "DTR", "CM108"].map(String::from));
    names.extend(civ.then(|| "CI-V".to_string()));
    names
}

/// The baud rates of CI-V.
const CIV_BAUD_RATES: [u32; 7] = [1200, 4800, 9600, 19200, 38400, 57600, 115200];

/// A CI-V address as Icom writes it: "A4h"; read with or without the h.
fn read_civ_address(dialog: &Control, name: &str, old: u32) -> u32 {
    let text = combo_text(dialog, name);
    let digits = text.trim().trim_end_matches(['h', 'H']);
    let read = u32::from_str_radix(digits, 16).ok();
    read.filter(|a| (1..=config::CIV_MAX_ADDRESS).contains(a)).unwrap_or(old)
}

/// The error corrections of the soundmodem dialog's list.
const FEC_METHODS: [config::SoundmodemFec; 4] = [
    config::SoundmodemFec::None,
    config::SoundmodemFec::Fx25,
    config::SoundmodemFec::Il2p,
    config::SoundmodemFec::Il2pCrc,
];

fn fec_names() -> Vec<String> {
    use i18n::form::soundmodem_device as t;
    vec![
        i18n::tr!(t::FEC_NONE).to_string(),
        "FX.25".into(),
        "IL2P".into(),
        i18n::tr!(t::FEC_IL2P_CRC).to_string(),
    ]
}

/// The PTT method chosen in the soundmodem dialog; `none` for CI-V too ([`civ_chosen`]).
fn ptt_method(dialog: &Control) -> Option<config::PttMethod> {
    let i = selected(dialog, soundmodem::PTT)?;
    Some(PTT_METHODS.get(i).copied().unwrap_or_default())
}

/// CI-V is chosen, the last of the PTT list.
fn civ_chosen(dialog: &Control) -> bool {
    selected(dialog, soundmodem::PTT) == Some(PTT_METHODS.len())
}

/// The ports the PTT method can use, the GPIO only for CM108, the addresses and the speed only
/// for CI-V (`civ`), nothing for none.
fn show_ptt_method(form: &mut Control, method: config::PttMethod, civ: bool) {
    use devices::ptt::PttKind;
    let kind = match method {
        _ if civ => PttKind::Civ,
        config::PttMethod::None => PttKind::None,
        config::PttMethod::Rts => PttKind::Rts,
        config::PttMethod::Dtr => PttKind::Dtr,
        config::PttMethod::Cm108 => PttKind::Cm108,
    };
    for c in [
        soundmodem::CIV_ADDRESS_LABEL,
        soundmodem::CIV_ADDRESS,
        soundmodem::CIV_OWN_LABEL,
        soundmodem::CIV_OWN,
        soundmodem::CIV_BAUD_LABEL,
        soundmodem::CIV_BAUD,
    ] {
        crate::controls::set_visible(form, c, civ);
    }
    crate::controls::set_visible(form, soundmodem::HINT, !civ);
    let port = combo_text(form, soundmodem::PTT_PORT);
    set_items(form, soundmodem::PTT_PORT, &devices::soundmodem::ptt_ports(kind), None);
    set_text(form, soundmodem::PTT_PORT, &port);
    let some = kind != PttKind::None;
    for c in [soundmodem::PTT_PORT_LABEL, soundmodem::PTT_PORT] {
        set_enabled(form, c, some);
    }
    for c in [soundmodem::GPIO_LABEL, soundmodem::GPIO] {
        set_enabled(form, c, kind == PttKind::Cm108);
    }
}

/// The PTT method of the soundmodem dialog changed: its ports and the GPIO.
pub fn soundmodem_ptt_changed(dialog: &mut Control) {
    if let Some(m) = ptt_method(dialog) {
        show_ptt_method(dialog, m, civ_chosen(dialog));
    }
}

/// A sound device list: the system's default first, then the devices found; the stored device
/// is added when it is not there (unplugged), so that OK keeps it.
fn show_sound_devices(form: &mut Control, name: &str, found: Vec<String>, stored: &str) {
    use i18n::form::soundmodem_device as t;
    let mut list = vec![i18n::tr!(t::DEFAULT_DEVICE).to_string()];
    list.extend(found);
    if !stored.is_empty() && !list[1..].iter().any(|d| d == stored) {
        list.push(stored.to_string());
    }
    let index =
        list[1..].iter().position(|d| !stored.is_empty() && d == stored).map_or(0, |i| i + 1);
    set_items(form, name, &list, Some(index));
}

/// The sound device chosen in a list of [`show_sound_devices`]: empty for the default.
fn read_sound_device(dialog: &Control, name: &str, old: &str) -> String {
    match selected(dialog, name) {
        Some(0) => String::new(),
        Some(i) => items(dialog, name).get(i).cloned().unwrap_or_else(|| old.to_string()),
        None => old.to_string(),
    }
}

/// The channels of the sound card in the lists of the soundmodem dialog; "both" first for
/// playing. For a core that does not know them they are not shown, unless one is set.
fn show_sound_channels(form: &mut Control, s: &SoundmodemSettings, known: bool) {
    use i18n::form::soundmodem_device as t;
    let sides = [i18n::tr!(t::CHANNEL_LEFT), i18n::tr!(t::CHANNEL_RIGHT)];
    let index = |c: config::SoundChannel| usize::from(c == config::SoundChannel::Right);
    set_items(form, soundmodem::INPUT_CHANNEL, &sides, Some(index(s.input_channel)));
    let all = [i18n::tr!(t::CHANNEL_BOTH), sides[0], sides[1]];
    let i = s.output_channel.map_or(0, |c| index(c) + 1);
    set_items(form, soundmodem::OUTPUT_CHANNEL, &all, Some(i));
    let set = s.input_channel != config::SoundChannel::Left || s.output_channel.is_some();
    for c in [
        soundmodem::INPUT_CHANNEL_LABEL,
        soundmodem::INPUT_CHANNEL,
        soundmodem::OUTPUT_CHANNEL_LABEL,
        soundmodem::OUTPUT_CHANNEL,
    ] {
        crate::controls::set_visible(form, c, known || set);
    }
}

impl DeviceDialog for SoundmodemSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        show_sound_channels(form, self, shown.hardware.sound_channels);
        set_caption(form, soundmodem::STATUS, &shown.status);
        show_sound_devices(
            form,
            soundmodem::INPUT,
            shown.hardware.sound_inputs.clone(),
            &self.input,
        );
        show_sound_devices(
            form,
            soundmodem::OUTPUT,
            shown.hardware.sound_outputs.clone(),
            &self.output,
        );
        let modes: Vec<&str> =
            devices::soundmodem::MODES.iter().map(|&b| devices::soundmodem::mode_name(b)).collect();
        let mode = devices::soundmodem::MODES.iter().position(|&b| b == self.baudrate);
        set_items(form, soundmodem::MODE, &modes, mode.or(Some(1)));
        set_text(form, soundmodem::LEVEL, &self.level.to_string());
        let fec = FEC_METHODS.iter().position(|&f| f == self.fec);
        set_items(form, soundmodem::FEC, &fec_names(), fec.or(Some(0)));
        let civ = self.civ.is_some();
        let index = PTT_METHODS.iter().position(|&m| m == self.ptt);
        set_items(
            form,
            soundmodem::PTT,
            &ptt_names(civ || shown.hardware.civ_ptt),
            if civ { Some(PTT_METHODS.len()) } else { index },
        );
        set_text(form, soundmodem::PTT_PORT, &self.ptt_port);
        show_ptt_method(form, self.ptt, civ);
        let c = self.civ.clone().unwrap_or_default();
        set_text(form, soundmodem::CIV_ADDRESS, &format!("{:02X}", c.address));
        set_text(form, soundmodem::CIV_OWN, &format!("{:02X}", c.own));
        let mut rates = CIV_BAUD_RATES.to_vec();
        if !rates.contains(&c.baudrate) {
            rates.push(c.baudrate);
        }
        let names: Vec<String> = rates.iter().map(u32::to_string).collect();
        let index = rates.iter().position(|&b| b == c.baudrate);
        set_items(form, soundmodem::CIV_BAUD, &names, index);
        set_text(form, soundmodem::GPIO, &self.gpio.to_string());
        set_text(form, soundmodem::TX_DELAY, &self.tx_delay.to_string());
        set_text(form, soundmodem::PERSIST, &self.persistence.to_string());
        set_text(form, soundmodem::SLOT_TIME, &self.slot_time.to_string());
        set_text(form, soundmodem::TX_TAIL, &self.tx_tail.to_string());
        set_checked(form, soundmodem::FULL_DUPLEX, self.full_duplex);
        show_ax25(form, &self.parameters);
        show_signal(form, shown.view.and_then(|v| v.signal.as_ref()));
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.input = read_sound_device(dialog, soundmodem::INPUT, &self.input);
        self.output = read_sound_device(dialog, soundmodem::OUTPUT, &self.output);
        let sides = [config::SoundChannel::Left, config::SoundChannel::Right];
        if let Some(i) = selected(dialog, soundmodem::INPUT_CHANNEL) {
            self.input_channel = sides.get(i).copied().unwrap_or_default();
        }
        if let Some(i) = selected(dialog, soundmodem::OUTPUT_CHANNEL) {
            self.output_channel = i.checked_sub(1).and_then(|i| sides.get(i).copied());
        }
        let mode =
            selected(dialog, soundmodem::MODE).and_then(|i| devices::soundmodem::MODES.get(i));
        self.baudrate = mode.copied().unwrap_or(self.baudrate);
        self.level = read_number(dialog, soundmodem::LEVEL, self.level as i64, 1, 100) as u32;
        let fec = selected(dialog, soundmodem::FEC).and_then(|i| FEC_METHODS.get(i));
        self.fec = fec.copied().unwrap_or(self.fec);
        self.ptt = ptt_method(dialog).unwrap_or(self.ptt);
        self.ptt_port = combo_text(dialog, soundmodem::PTT_PORT).trim().to_string();
        self.civ = civ_chosen(dialog).then(|| {
            let old = self.civ.clone().unwrap_or_default();
            let rate = selected(dialog, soundmodem::CIV_BAUD)
                .and_then(|i| items(dialog, soundmodem::CIV_BAUD).get(i)?.parse().ok());
            config::CivSettings {
                address: read_civ_address(dialog, soundmodem::CIV_ADDRESS, old.address),
                own: read_civ_address(dialog, soundmodem::CIV_OWN, old.own),
                baudrate: rate.unwrap_or(old.baudrate),
            }
        });
        if self.civ.is_some() || matches!(self.ptt, config::PttMethod::Rts | config::PttMethod::Dtr)
        {
            self.ptt_port = devices::tnc::normalize_port_name(&self.ptt_port);
        }
        self.gpio = read_number(dialog, soundmodem::GPIO, self.gpio as i64, 1, 8) as u32;
        let byte = |name: &str, old: u32| read_number(dialog, name, old as i64, 0, 255) as u32;
        self.tx_delay = byte(soundmodem::TX_DELAY, self.tx_delay);
        self.persistence = byte(soundmodem::PERSIST, self.persistence);
        self.slot_time = byte(soundmodem::SLOT_TIME, self.slot_time);
        self.tx_tail = byte(soundmodem::TX_TAIL, self.tx_tail);
        self.full_duplex = checked(dialog, soundmodem::FULL_DUPLEX).unwrap_or(self.full_duplex);
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

impl DeviceDialog for HostmodeSerialSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        // Windows numbers COM ports up to COM255
        let (ports, port) = hostmode_ports(self, shown.hardware);
        set_items(form, hostmode::PORT, &ports, port);
        // a baud rate not in the list is added, so that OK keeps it
        let mut bauds: Vec<String> = HOSTMODE_BAUDRATES.iter().map(u32::to_string).collect();
        let mut index = HOSTMODE_BAUDRATES.iter().position(|&b| b == self.baudrate);
        if index.is_none() && self.baudrate > 0 {
            bauds.push(self.baudrate.to_string());
            index = Some(bauds.len() - 1);
        }
        set_items(form, hostmode::BAUD_RATE, &bauds, index);
        set_memo_lines(form, hostmode::INIT, &self.init);
        set_memo_lines(form, hostmode::DEINIT, &self.deinit);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, hardware: &Hardware) {
        // nothing selected: the value stays
        let ports = items(dialog, hostmode::PORT);
        if let Some(p) = selected(dialog, hostmode::PORT).and_then(|i| ports.get(i)) {
            set_hostmode_port(self, p, hardware);
        }
        let bauds = items(dialog, hostmode::BAUD_RATE);
        if let Some(b) = selected(dialog, hostmode::BAUD_RATE).and_then(|i| bauds.get(i)) {
            self.baudrate = b.parse().unwrap_or(38400);
        }
        self.init = memo_lines(dialog, hostmode::INIT);
        self.deinit = memo_lines(dialog, hostmode::DEINIT);
    }
}

impl DeviceDialog for FlexnetDialog {
    fn show(&self, form: &mut Control, shown: &Shown) {
        let ready = shown.state == Some(DeviceStatus::Ready);
        let heading = match shown.state {
            // the kernel's version, else the status
            Some(DeviceStatus::Ready) => shown
                .view
                .map(|v| v.version.clone())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| shown.status.clone()),
            Some(DeviceStatus::Inactive) | None => {
                i18n::device::FLEXNET_INACTIVE.text().to_string()
            }
            Some(_) => shown.status.clone(),
        };
        set_caption(form, flexnet::HEADING, &heading);
        let channels: Vec<String> = match shown.view {
            Some(v) if ready => v
                .radio
                .iter()
                .map(|(h, n)| h.number().map_or(n.clone(), |no| format!("{no} {n}")))
                .collect(),
            _ => Vec::new(),
        };
        set_items(form, flexnet::CHANNELS, &channels, None);
    }
}

/// The layer 2 parameters of a device with Paxon's own AX.25.
fn ax25_text(k: &DeviceKind) -> Option<&str> {
    match k {
        DeviceKind::Axudp(a) => Some(&a.parameters),
        DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Aatis(t) => Some(&t.parameters),
        DeviceKind::Pr430(p) => Some(&p.parameters),
        DeviceKind::Direwolf(d) => Some(&d.parameters),
        DeviceKind::Agwpe(a) => Some(&a.parameters),
        DeviceKind::Soundmodem(s) => Some(&s.parameters),
        _ => None,
    }
}

/// Whether the device has to be opened again for the new settings (otherwise only the layer 2
/// parameters or the init commands change): `AxudpParams::needs_restart`,
/// `TncParams::needs_restart`, a hostmode TNC on another port or with another baud rate.
pub fn needs_restart(old: &DeviceKind, new: &DeviceKind) -> bool {
    use crate::ports::DeviceSpec;
    use crate::setup::device_spec;
    match (old, new) {
        (DeviceKind::HostmodeSerial(a), DeviceKind::HostmodeSerial(b)) => {
            a.port != b.port || a.baudrate != b.baudrate
        }
        (DeviceKind::Flexnet, DeviceKind::Flexnet) => false,
        (DeviceKind::Node(_), DeviceKind::Node(_)) => false,
        _ => match (device_spec(old), device_spec(new)) {
            (Some(DeviceSpec::Axudp(a)), Some(DeviceSpec::Axudp(b))) => a.needs_restart(&b),
            (Some(DeviceSpec::Tnc(k, a)), Some(DeviceSpec::Tnc(l, b))) => {
                k != l || a.needs_restart(&b)
            }
            _ => true,
        },
    }
}

/// The index of a version in the version list of the AX.25 page.
fn version_index(v: ax25::Version) -> usize {
    match v {
        ax25::Version::V20 => 0,
        ax25::Version::Accept => 1,
        ax25::Version::Connect => 2,
    }
}

/// The stored layer 2 parameters in the fields of the AX.25 page.
pub fn show_ax25(form: &mut Control, stored: &str) {
    let p = ax25::Params::parse(stored);
    set_selected(form, ax25_page::VERSION, Some(version_index(p.ax25_version())));
    set_text(form, ax25_page::MAX_FRAME_EXT, &p.max_frame_ext.to_string());
    set_text(form, ax25_page::MAX_FRAME, &p.max_frame.to_string());
    set_text(form, ax25_page::RTT, &p.irtt.to_string());
    set_text(form, ax25_page::TRIES, &p.n2.to_string());
    set_text(form, ax25_page::MIN_OUTAGE, &(p.min_outage / 1000).to_string());
    set_text(form, ax25_page::T2, &p.t2.to_string());
    set_text(form, ax25_page::T3, &(p.t3 / 1000).to_string());
    set_text(form, ax25_page::I_POLL, &p.ipoll.to_string());
    set_text(form, ax25_page::MAX_LINKS, &p.max_links.to_string());
    set_checked(form, ax25_page::DIGIPEAT, p.digipeat);
    set_checked(form, ax25_page::UI_POLL, p.ui_poll);
}

/// The fields of the AX.25 page as stored text (one parameter per line); a field that is no
/// number keeps the value of `old`, the others are limited to their range. The version is
/// stored only when it is not the default or was stored before.
pub fn read_ax25(form: &Control, old: &str) -> String {
    let mut p = ax25::Params::parse(old);
    let versions = [ax25::Version::V20, ax25::Version::Accept, ax25::Version::Connect];
    if let Some(&v) = selected(form, ax25_page::VERSION).and_then(|i| versions.get(i))
        && (p.version.is_some() || v != p.ax25_version())
    {
        p.version = Some(v);
    }
    let n = |name: &str, old: i64, min: i64, max: i64| read_number(form, name, old, min, max);
    p.max_frame = n(ax25_page::MAX_FRAME, p.max_frame as i64, 1, 7) as u32;
    p.irtt = n(ax25_page::RTT, p.irtt as i64, MIN_RTT, MAX_RTT) as u32;
    p.n2 = n(ax25_page::TRIES, p.n2 as i64, 0, 127) as u32;
    // in seconds; a value of the text that is no whole second stays unless changed
    let outage = (p.min_outage / 1000) as i64;
    let shown = n(ax25_page::MIN_OUTAGE, outage, 0, MAX_OUTAGE);
    if shown != outage {
        p.min_outage = shown as u32 * 1000;
    }
    p.t2 = n(ax25_page::T2, p.t2 as i64, 10, MAX_T2) as u32;
    p.t3 = n(ax25_page::T3, (p.t3 / 1000) as i64, 0, MAX_T3) as u32 * 1000;
    p.ipoll = n(ax25_page::I_POLL, p.ipoll as i64, 0, ax25::MAX_INFO as i64 + 1) as usize;
    p.max_links = n(ax25_page::MAX_LINKS, p.max_links as i64, 1, 100) as usize;
    p.digipeat = checked(form, ax25_page::DIGIPEAT).unwrap_or(p.digipeat);
    p.ui_poll = checked(form, ax25_page::UI_POLL).unwrap_or(p.ui_poll);
    p.max_frame_ext = n(ax25_page::MAX_FRAME_EXT, p.max_frame_ext as i64, 1, 127) as u32;
    p.to_text()
}

/// Selects item `i` of the add dialog's list (for tests and the keyboard).
pub fn select_class(dialog: &mut Control, i: usize) {
    set_selected(dialog, add_dev::KINDS, Some(i));
}

#[cfg(test)]
mod hostmode_port_tests {
    use super::*;

    fn core_on(system: &str, serial_ports: &[&str]) -> Hardware {
        let serial_ports = serial_ports.iter().map(|p| p.to_string()).collect();
        Hardware { serial_ports, system: system.into(), ..Hardware::default() }
    }

    #[test]
    fn hostmode_port_by_number_or_name() {
        let linux = core_on("linux", &[]);
        let mut h = HostmodeSerialSettings::default();
        // a USB adapter by its name
        set_hostmode_port(&mut h, "/dev/ttyUSB0", &linux);
        assert_eq!(h.port, "/dev/ttyUSB0");
        assert_eq!(crate::setup::hostmode_port(&h), "/dev/ttyUSB0");
        assert_eq!(hostmode_text(&h), "/dev/ttyUSB0, 38400");
        let (ports, index) = hostmode_ports(&h, &linux);
        assert_eq!(index.map(|i| ports[i].as_str()), Some("/dev/ttyUSB0"));
        // nothing chosen: the port stays
        set_hostmode_port(&mut h, "", &linux);
        assert_eq!(h.port, "/dev/ttyUSB0");
        // a COM port is stored as "COMn" for a core on Windows
        let windows = core_on("windows", &["COM3"]);
        set_hostmode_port(&mut h, "com4", &windows);
        assert_eq!(h.port, "COM4");
        assert_eq!(hostmode_text(&h), "COM4, 38400");
        let (ports, index) = hostmode_ports(&h, &windows);
        assert_eq!((ports.len(), index), (255, Some(3)));
    }

    /// The hostmode dialog lists the ports as the core's system names them, whatever the
    /// window's system is.
    #[test]
    fn hostmode_ports_of_the_core_system() {
        // "COM2" of the Delphi settings is the second serial port of a core on Linux
        let h = HostmodeSerialSettings { port: "COM2".into(), ..Default::default() };
        let linux = core_on("linux", &["/dev/ttyUSB0"]);
        let (ports, index) = hostmode_ports(&h, &linux);
        assert_eq!(ports, ["/dev/ttyS1", "/dev/ttyUSB0"]);
        assert_eq!(index, Some(0));
        // the port unchanged: it stays as stored
        let mut kept = h.clone();
        set_hostmode_port(&mut kept, "/dev/ttyS1", &linux);
        assert_eq!(kept.port, "COM2");
        // another port of the core's list: by its name
        set_hostmode_port(&mut kept, "/dev/ttyUSB0", &linux);
        assert_eq!(kept.port, "/dev/ttyUSB0");
        // a core on Windows: COM1..COM255
        let (ports, index) = hostmode_ports(&h, &core_on("windows", &[]));
        assert_eq!((ports.len(), index), (255, Some(1)));
    }
}

#[cfg(test)]
mod device_class_tests {
    use super::*;

    #[test]
    fn every_class_has_its_name_device_and_form() {
        let names: Vec<&str> = DeviceClass::ALL.iter().map(|c| c.name()).collect();
        let all = [
            "6PACK",
            "AATiS",
            "AGWPE",
            "AXUDP",
            "Direwolf",
            "Hostmode",
            "KISS",
            "PaxNet",
            "PC/FlexNet",
            "PR430",
            "Soundmodem",
        ];
        assert_eq!(names, all);
        // FlexNet exists on Windows only
        for system in ["linux", "windows", "macos"] {
            assert_eq!(DeviceClass::Flexnet.offered(system, &[]), system == "windows");
            assert!(!DeviceClass::Agwpe.offered(system, &[DeviceClass::Agwpe]), "a core of before");
            let mut others = DeviceClass::ALL.iter().filter(|&&c| c != DeviceClass::Flexnet);
            assert!(others.all(|c| c.offered(system, &[])));
        }
        // the list of the add dialog is sorted by name
        assert!(names.is_sorted_by_key(|n| n.to_lowercase()));
        for c in DeviceClass::ALL {
            // a new device is of the class it was asked for
            assert_eq!(DeviceClass::of(&c.new_device()), c);
            assert!(crate::forms::by_name(c.form()).is_some(), "{c:?}: no form {}", c.form());
        }
        // KISS, 6PACK, AATiS and Direwolf share a dialog, the others have their own
        assert_eq!(DeviceClass::Kiss.form(), DeviceClass::Sixpack.form());
        assert_eq!(DeviceClass::Kiss.form(), DeviceClass::Aatis.form());
        assert_eq!(DeviceClass::Kiss.form(), DeviceClass::Direwolf.form());
        let forms: std::collections::BTreeSet<&str> =
            DeviceClass::ALL.iter().map(|c| c.form()).collect();
        assert_eq!(forms.len(), 8);
    }
}

#[cfg(test)]
mod pr430_tests {
    use super::*;

    #[test]
    fn frequency_and_shift_texts() {
        assert_eq!(mhz_text(0), "");
        assert_eq!(mhz_text(438_300_000), "438.300");
        assert_eq!(mhz_text(438_312_500), "438.3125");
        assert_eq!(parse_mhz(""), Some(0));
        assert_eq!(parse_mhz(" 438,3 "), Some(438_300_000));
        // on the 12.5 kHz raster
        assert_eq!(parse_mhz("438.31"), Some(438_312_500));
        // on 2 m too, not between the bands
        assert_eq!(parse_mhz("144,8"), Some(144_800_000));
        assert_eq!(parse_mhz("146.1"), None);
        assert_eq!(parse_mhz("440.1"), None);
        assert_eq!(parse_mhz("abc"), None);
        assert_eq!(shift_text(-7_600_000), "-7.6");
        assert_eq!(shift_text(0), "0.0");
        assert_eq!(shift_values(0).len(), 9);
        assert_eq!(shift_values(-2_000_000)[2], -2_000_000);
        // what the dialog takes, the settings keep
        for (hz, kept) in [(144_800_000, 144_800_000), (433_775_000, 433_775_000), (150_000_000, 0)]
        {
            let p = Pr430Settings { frequency: hz, ..Default::default() };
            let mut kind = DeviceKind::Pr430(p.clone());
            kind.normalize();
            assert_eq!(kind, DeviceKind::Pr430(Pr430Settings { frequency: kept, ..p }));
        }
        let p = Pr430Settings { port: "COM5".into(), frequency: 438_300_000, ..Default::default() };
        assert_eq!(pr430_text(&p), "COM5, 438.300 MHz");
    }

    /// The AATiS dialog offers the modes for the baud rate and keeps the one chosen; the
    /// settings know the same modes as the modem.
    #[test]
    fn the_aatis_dialog_shows_and_keeps_the_mode() {
        assert_eq!(config::AATIS_MODES, devices::aatis::MODES);
        let build = crate::forms::by_name(tnc::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let mut t = TncSettings { baudrate: 9612, ..TncSettings::default() };
        let shown = Shown {
            class: DeviceClass::Aatis,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
            channels: Vec::new(),
        };
        t.show(&mut form, &shown);
        assert_eq!(combo_text(&form, tnc::BAUD_RATE), "9600/1200");
        let modes = items(&form, tnc::BAUD_RATE);
        assert_eq!(modes, ["9600", "4800", "1200", "9600/1200", "1200/9600"]);
        let label = i18n::tr!(i18n::form::tnc_device::MODE_LABEL).to_string();
        assert_eq!(crate::controls::caption(&form, tnc::BAUD_RATE_LABEL), Some(label));
        assert!(!form.find(tnc::RTS_CTS).expect("RTS/CTS").visible);
        assert!(form.caption().starts_with("AATiS"));
        t.baudrate = 0;
        t.read(&form, DeviceClass::Aatis, &NO_HARDWARE);
        assert_eq!(t.baudrate, 9612);
        assert_eq!(aatis_text(&t), "AATiS, 9600/1200");
    }

    /// The dialog of PaxNet: the channels by their radio IDs, a switched off one whose device
    /// is gone stays so; numbers out of range are limited, empty lines dropped.
    #[test]
    fn the_paxnet_dialog_shows_and_keeps_the_settings() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let mut n = NodeSettings {
            call: "DB0ABC".into(),
            ssid_high: 3,
            ports_off: vec!["KISSCOM3".into(), "GONE".into()],
            greeting: "Hallo\nim Netz".into(),
            blocked: vec!["DL9*".into()],
            ..NodeSettings::default()
        };
        let info = |name: &str, id: &str| paxcore::PortInfo {
            name: name.into(),
            id: id.into(),
            ready_text: String::new(),
        };
        let shown = Shown {
            class: DeviceClass::Node,
            status: "Bereit".into(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
            channels: vec![(0, info("AXUDP", "AXUDP10093")), (2, info("KISS", "KISSCOM3"))],
        };
        n.show(&mut form, &shown);
        let rows = &form.find_list(node::PORTS).unwrap().rows;
        let checks: Vec<bool> = rows.iter().map(|r| r.check.is_checked()).collect();
        assert_eq!(checks, [true, false]);
        assert_eq!(rows[1].cells[..2], ["2", "KISS"]);
        // read back unchanged
        let mut same = n.clone();
        same.read(&form, DeviceClass::Node, &NO_HARDWARE);
        same.ports_off.sort();
        assert_eq!(
            same,
            NodeSettings { ports_off: vec!["GONE".into(), "KISSCOM3".into()], ..n.clone() }
        );
        assert_eq!(node_text(&n), "DB0ABC-0..3");
        // changed
        let rows = &mut form.find_list_mut(node::PORTS).unwrap().rows;
        rows[0].check = RowCheck::Unchecked;
        rows[1].check = RowCheck::Checked;
        set_text(&mut form, node::CALL, " db0xyz ");
        set_text(&mut form, node::SSID_HIGH, "99");
        set_text(&mut form, node::TIMEOUT, "0");
        set_text(&mut form, node::BLOCKED, "DL9*\n\n2:DL* 3\n");
        n.read(&form, DeviceClass::Node, &NO_HARDWARE);
        assert_eq!((n.call.as_str(), n.ssid_high, n.timeout), ("DB0XYZ", 15, 0));
        assert_eq!(n.ports_off, ["GONE", "AXUDP10093"]);
        assert_eq!(n.blocked, ["DL9*", "2:DL* 3"]);
        assert_eq!(n.greeting, "Hallo\nim Netz");
    }

    /// Two AXUDP devices on one UDP port have the same radio ID: each has choices of its own, and
    /// the radio ID alone, which means both, is told apart once one of them is switched.
    #[test]
    fn the_paxnet_dialog_tells_channels_on_one_udp_port_apart() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let info = |name: &str| paxcore::PortInfo {
            name: format!("AXUDP {name}"),
            id: "AXUDP10093".into(),
            ready_text: String::new(),
        };
        let shown = Shown {
            class: DeviceClass::Node,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
            channels: vec![(0, info("Nord")), (1, info("Sued")), (2, info("West"))],
        };
        let mut n = NodeSettings {
            ports_off: vec!["AXUDP10093 Sued".into()],
            closed_ports: vec!["AXUDP10093".into()],
            ..Default::default()
        };
        n.show(&mut form, &shown);
        let rows = |form: &Control| form.find_list(node::PORTS).unwrap().rows.clone();
        assert_eq!(
            rows(&form).iter().map(|r| r.check.is_checked()).collect::<Vec<_>>(),
            [true, false, true]
        );
        assert!(rows(&form).iter().all(|r| r.cells[2] == "ohne Benutzer"));
        // nothing switched, nothing written anew
        let mut same = n.clone();
        same.read(&form, DeviceClass::Node, &NO_HARDWARE);
        assert_eq!(same, n);
        // users on the first, the others stay without
        set_checked(&mut form, node::USERS, true);
        assert!(node_choice_changed(&mut form, node::USERS));
        form.find_list_mut(node::PORTS).unwrap().rows[1].check = RowCheck::Checked;
        n.read(&form, DeviceClass::Node, &NO_HARDWARE);
        assert_eq!(n.closed_ports, ["AXUDP10093 Sued", "AXUDP10093 West"]);
        assert!(n.ports_off.is_empty());
    }

    /// A channel renamed, or with another radio ID, keeps what is set for it in PaxNet.
    #[test]
    fn paxnet_knows_a_renamed_channel() {
        let info = |name: &str, id: &str| paxcore::PortInfo {
            name: name.into(),
            id: id.into(),
            ready_text: String::new(),
        };
        let renamed = |list: &[&str], old, new, shared| {
            let list = list.iter().map(|p| p.to_string()).collect();
            let mut n = NodeSettings { closed_ports: list, ..Default::default() };
            let changed = rename_port(&mut n, old, new, shared);
            assert!(n.ports_off.is_empty());
            (n.closed_ports.join(","), changed)
        };
        let is = |s: &str, changed| (s.to_string(), changed);
        let (nord, ost) = (&info("AXUDP Nord", "AXUDP10093"), &info("AXUDP Ost", "AXUDP10093"));
        assert_eq!(
            renamed(&["X", "AXUDP10093 Nord"], nord, ost, false),
            is("X,AXUDP10093 Ost", true)
        );
        // the radio ID alone means it under any name, but not on another UDP port
        assert_eq!(renamed(&["AXUDP10093"], nord, ost, false), is("AXUDP10093", false));
        let other = &info("AXUDP Nord", "AXUDP93");
        assert_eq!(
            renamed(&["AXUDP10093"], nord, other, false),
            is("AXUDP10093,AXUDP93 Nord", true)
        );
        // another device has the old name still
        let both = is("AXUDP10093 Nord,AXUDP10093 Ost", true);
        assert_eq!(renamed(&["AXUDP10093 Nord"], nord, ost, true), both);
        let (com3, com4) = (&info("KISS COM3", "KISSCOM3"), &info("KISS COM4", "KISSCOM4"));
        assert_eq!(renamed(&["KISSCOM3"], com3, com4, false), is("KISSCOM4", true));
        // not in the list, or not renamed
        assert_eq!(renamed(&["X"], com3, com4, false), is("X", false));
        assert_eq!(renamed(&["KISSCOM3"], com3, com3, true), is("KISSCOM3", false));
    }

    /// What PaxNet does on a channel: the check boxes show and change the one selected, one
    /// switched off has none to choose, and a channel whose device is gone keeps what is set.
    /// The dialog as it opens gives the defaults.
    #[test]
    fn the_paxnet_dialog_chooses_for_each_channel() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let info = |id: &str| paxcore::PortInfo { id: id.into(), ..Default::default() };
        let shown = Shown {
            class: DeviceClass::Node,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
            channels: vec![(0, info("AXUDP10093")), (1, info("KISSCOM3"))],
        };
        let mut n = NodeSettings::default();
        n.show(&mut form, &shown);
        n.read(&form, DeviceClass::Node, &NO_HARDWARE);
        assert_eq!(n, NodeSettings::default());

        n.closed_ports = vec!["KISSCOM3".into()];
        n.netrom_ports = vec!["GONE".into(), "AXUDP10093".into()];
        n.links = vec!["1 DB0XYZ".into()];
        n.sysop_password = " geheim".into();
        n.show(&mut form, &shown);
        let boxes = |form: &Control| {
            NODE_CHOICES.map(|(_, name, ..)| {
                let on = form.find(name).unwrap().enabled;
                (checked(form, name).unwrap(), on)
            })
        };
        let property = |form: &Control, row: usize| {
            form.find_list(node::PORTS).unwrap().rows[row].cells[2].clone()
        };
        assert_eq!(boxes(&form), [(true, true), (false, true), (true, true), (false, true)]);
        assert_eq!([property(&form, 0), property(&form, 1)], ["NODES", "ohne Benutzer"]);
        // the other channel: DAMA master, and users
        widgets::lists::select_row(form.find_list_mut(node::PORTS).unwrap(), Some(1));
        node_channel_changed(&mut form);
        assert_eq!(boxes(&form), [(false, true), (false, true), (false, true), (false, true)]);
        set_checked(&mut form, node::USERS, true);
        set_checked(&mut form, node::DAMA, true);
        assert!(node_choice_changed(&mut form, node::DAMA));
        assert!(!node_choice_changed(&mut form, node::PORTS));
        assert_eq!(property(&form, 1), "DAMA-Master");
        // switched off there is nothing to choose
        form.find_list_mut(node::PORTS).unwrap().rows[1].check = RowCheck::Unchecked;
        node_channel_changed(&mut form);
        assert!(boxes(&form).iter().all(|(_, enabled)| !enabled));
        set_text(&mut form, node::HORIZON, "1");
        set_text(&mut form, node::ALIAS, "abcnode");
        let mut m = n.clone();
        m.read(&form, DeviceClass::Node, &NO_HARDWARE);
        assert_eq!(m.ports_off, ["KISSCOM3"]);
        assert_eq!(m.netrom_ports, ["GONE", "AXUDP10093"]);
        assert_eq!(m.dama_ports, ["KISSCOM3"]);
        assert!(m.closed_ports.is_empty() && m.find_ports.is_empty());
        assert_eq!((m.horizon, m.alias.as_str()), (16, "ABCNOD"));
        assert_eq!((&m.links, m.sysop_password.as_str()), (&n.links, " geheim"));
    }

    /// The Direwolf dialog asks for the computer and the TCP port, keeps what is typed and
    /// limits the port; the device runs on the address of both.
    #[test]
    fn the_direwolf_dialog_shows_and_keeps_the_address() {
        let build = crate::forms::by_name(tnc::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let mut d = DirewolfSettings::default();
        let shown = Shown {
            class: DeviceClass::Direwolf,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
            channels: Vec::new(),
        };
        d.show(&mut form, &shown);
        assert!(form.caption().starts_with("Direwolf"));
        assert_eq!(combo_text(&form, tnc::PORT), "localhost");
        assert_eq!(combo_text(&form, tnc::BAUD_RATE), "8001");
        let label = i18n::tr!(i18n::form::tnc_device::TCP_PORT_LABEL).to_string();
        assert_eq!(crate::controls::caption(&form, tnc::BAUD_RATE_LABEL), Some(label));
        assert!(!form.find(tnc::RTS_CTS).expect("RTS/CTS").visible);
        assert!(form.find(tnc::KISS_PORT).expect("KISS port").visible);
        assert!(!checked(&form, tnc::SEND_PARAMS).expect("send parameters"));
        assert_eq!(direwolf_text(&d), "localhost:8001");
        // AXUDP: the other station's address, an IPv6 address in brackets
        let axudp = |host: &str| {
            axudp_text(&AxudpSettings { host: host.into(), remote_port: 93, ..Default::default() })
        };
        assert_eq!(axudp("db0xyz.de"), "db0xyz.de:93");
        assert_eq!(axudp("44.1.2.3"), "44.1.2.3:93");
        assert_eq!(axudp("2001:db8::1"), "[2001:db8::1]:93");
        assert_eq!(axudp(" "), "-");

        set_text(&mut form, tnc::PORT, " pi.local ");
        set_text(&mut form, tnc::BAUD_RATE, "70000");
        set_text(&mut form, tnc::KISS_PORT, "1");
        d.read(&form, DeviceClass::Direwolf, &NO_HARDWARE);
        assert_eq!((d.host.as_str(), d.port, d.kiss_port), ("pi.local", 65535, 1));
        let kind = DeviceKind::Direwolf(d.clone());
        let Some(crate::ports::DeviceSpec::Tnc(k, p)) = crate::setup::device_spec(&kind) else {
            panic!("no TNC");
        };
        let direwolf = devices::tnc::TncKind::Direwolf;
        assert_eq!((k, p.port.as_str(), p.kiss_port), (direwolf, "pi.local:65535", 1));
        // another channel opens the connection again, other layer 2 parameters do not
        let mut e = d.clone();
        e.parameters = "O 2".into();
        assert!(!needs_restart(&kind, &DeviceKind::Direwolf(e)));
        let mut e = d.clone();
        e.kiss_port = 2;
        assert!(needs_restart(&kind, &DeviceKind::Direwolf(e)));
    }

    /// The AGWPE dialog keeps the server, its radio port and the login, limits the numbers and
    /// hides the password; the device logs in only with a user. Another server, radio port or
    /// login opens the connection again, other layer 2 parameters do not.
    #[test]
    fn the_agwpe_dialog_keeps_the_server_and_the_login() {
        let build = crate::forms::by_name(agwpe::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let mut a = AgwpeSettings::default();
        let shown = Shown {
            class: DeviceClass::Agwpe,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
            channels: Vec::new(),
        };
        a.show(&mut form, &shown);
        assert_eq!(text(&form, agwpe::HOST).as_deref(), Some("localhost"));
        assert_eq!(text(&form, agwpe::TCP_PORT).as_deref(), Some("8000"));
        assert_eq!(text(&form, agwpe::RADIO_PORT).as_deref(), Some("1"));
        assert_eq!(agwpe_text(&a), "localhost:8000");
        let password = form.find(agwpe::PASSWORD).expect("password");
        assert!(
            matches!(&password.kind, widgets::widget::Kind::Edit(e) if e.password_char.is_some())
        );
        let spec =
            |a: &AgwpeSettings| match crate::setup::device_spec(&DeviceKind::Agwpe(a.clone())) {
                Some(crate::ports::DeviceSpec::Tnc(devices::tnc::TncKind::Agwpe, p)) => p,
                _ => panic!("no AGWPE device"),
            };
        assert_eq!((spec(&a).kiss_port, spec(&a).login), (0, None));

        set_text(&mut form, agwpe::HOST, " pi.local ");
        set_text(&mut form, agwpe::TCP_PORT, "70000");
        set_text(&mut form, agwpe::RADIO_PORT, "2");
        set_text(&mut form, agwpe::USER, " dl1abc ");
        set_text(&mut form, agwpe::PASSWORD, "geheim ");
        a.read(&form, DeviceClass::Agwpe, &NO_HARDWARE);
        assert_eq!((a.host.as_str(), a.port, a.radio_port), ("pi.local", 65535, 2));
        assert_eq!(agwpe_text(&a), "pi.local:65535 #2");
        let p = spec(&a);
        assert_eq!((p.port.as_str(), p.kiss_port), ("pi.local:65535", 1));
        let login = devices::agwpe::Login { user: "dl1abc".into(), password: "geheim ".into() };
        assert_eq!(p.login, Some(login));

        let kind = DeviceKind::Agwpe(a.clone());
        let restarts = |change: fn(&mut AgwpeSettings)| {
            let mut e = a.clone();
            change(&mut e);
            needs_restart(&kind, &DeviceKind::Agwpe(e))
        };
        assert!(!restarts(|e| e.parameters = "O 2".into()));
        assert!(restarts(|e| e.host = "localhost".into()));
        assert!(restarts(|e| e.radio_port = 1));
        assert!(restarts(|e| e.password.clear()));
    }

    /// The soundmodem dialog: the system's default as the first device, the mode, the PTT with
    /// its port and GPIO, limited numbers; another mode or level opens the device again, other
    /// layer 2 parameters do not.
    #[test]
    fn the_soundmodem_dialog_reads_its_settings() {
        let build = crate::forms::by_name(soundmodem::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let mut s =
            SoundmodemSettings { output: "Lautsprecher (USB)".into(), ..Default::default() };
        let shown = Shown {
            class: DeviceClass::Soundmodem,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
            channels: Vec::new(),
        };
        s.show(&mut form, &shown);
        assert_eq!(selected(&form, soundmodem::INPUT), Some(0));
        let chosen = |name: &str| {
            let i = selected(&form, name).expect("chosen");
            items(&form, name)[i].clone()
        };
        // a device not plugged in stays in the list and chosen
        assert_eq!(chosen(soundmodem::OUTPUT), "Lautsprecher (USB)");
        assert_eq!(chosen(soundmodem::MODE), "1200 Bd AFSK");
        // the list is in the program's language, not the form's
        assert_eq!(selected(&form, soundmodem::FEC), Some(0));
        assert_eq!(selected(&form, soundmodem::PTT), Some(0));
        assert!(!form.find(soundmodem::GPIO).expect("gpio").enabled);
        set_selected(&mut form, soundmodem::PTT, Some(3));
        soundmodem_ptt_changed(&mut form);
        assert!(form.find(soundmodem::GPIO).expect("gpio").enabled);
        set_selected(&mut form, soundmodem::MODE, Some(2));
        set_text(&mut form, soundmodem::LEVEL, "300");
        set_selected(&mut form, soundmodem::FEC, Some(3));
        set_text(&mut form, soundmodem::GPIO, "4");
        set_text(&mut form, soundmodem::TX_DELAY, "20");
        set_checked(&mut form, soundmodem::FULL_DUPLEX, true);
        s.read(&form, DeviceClass::Soundmodem, &NO_HARDWARE);
        assert_eq!(s.input, "");
        assert_eq!(s.output, "Lautsprecher (USB)");
        assert_eq!((s.baudrate, s.level, s.gpio, s.tx_delay), (9600, 100, 4, 20));
        assert_eq!(s.ptt, config::PttMethod::Cm108);
        assert_eq!(s.fec, config::SoundmodemFec::Il2pCrc);
        assert!(s.full_duplex);

        let kind = DeviceKind::Soundmodem(s.clone());
        let Some(crate::ports::DeviceSpec::Tnc(devices::tnc::TncKind::Soundmodem, p)) =
            crate::setup::device_spec(&kind)
        else {
            panic!("no soundmodem");
        };
        let sound = p.sound.as_ref().expect("sound");
        assert_eq!((sound.level, sound.ptt.gpio), (100, 4));
        assert_eq!(sound.fec, devices::soundmodem::Fec::Il2pCrc);
        assert_eq!(sound.ptt.kind, devices::ptt::PttKind::Cm108);
        assert_eq!(soundmodem_text(&s), "default, 9600 Bd G3RUH");
        let mut e = s.clone();
        e.parameters = "O 2".into();
        assert!(!needs_restart(&kind, &DeviceKind::Soundmodem(e)));
        let mut e = s.clone();
        e.level = 40;
        assert!(needs_restart(&kind, &DeviceKind::Soundmodem(e)));
        let mut e = s.clone();
        e.fec = config::SoundmodemFec::Fx25;
        assert!(needs_restart(&kind, &DeviceKind::Soundmodem(e)));
    }

    /// The channels of the sound card, for a core that knows them; a second modem on the
    /// recording device gets a number of its own.
    #[test]
    fn the_soundmodem_dialog_offers_the_channels() {
        use config::SoundChannel::{Left, Right};
        let load = |s: &SoundmodemSettings, hardware: &Hardware| {
            let build = crate::forms::by_name(soundmodem::FORM).expect("form");
            let mut form = build(i18n::Language::German, &crate::resources::fonts());
            let class = DeviceClass::Soundmodem;
            let shown = Shown {
                class,
                status: String::new(),
                state: None,
                view: None,
                hardware,
                channels: Vec::new(),
            };
            s.show(&mut form, &shown);
            form
        };
        let hardware = Hardware { sound_channels: true, ..NO_HARDWARE.clone() };
        let mut s = SoundmodemSettings::default();
        let visible = |f: &Control| f.find(soundmodem::INPUT_CHANNEL).expect("channel").visible;
        assert!(!visible(&load(&s, &NO_HARDWARE)));
        let mut form = load(&s, &hardware);
        assert!(visible(&form));
        assert_eq!(items(&form, soundmodem::OUTPUT_CHANNEL).len(), 3);
        s.read(&form, DeviceClass::Soundmodem, &hardware);
        assert_eq!((s.input_channel, s.output_channel), (Left, None));
        set_selected(&mut form, soundmodem::INPUT_CHANNEL, Some(1));
        set_selected(&mut form, soundmodem::OUTPUT_CHANNEL, Some(1));
        s.read(&form, DeviceClass::Soundmodem, &hardware);
        assert_eq!((s.input_channel, s.output_channel), (Right, Some(Left)));
        assert_eq!(soundmodem_text(&s), "default (R), 1200 Bd AFSK");
        let form = load(&s, &NO_HARDWARE);
        assert!(visible(&form));
        assert_eq!(selected(&form, soundmodem::OUTPUT_CHANNEL), Some(1));

        let of = |input: &str| {
            let s = SoundmodemSettings { input: input.into(), ..Default::default() };
            Device::new(DeviceKind::Soundmodem(s))
        };
        let mut page = DevicePage::new(&[of("USB"), of("Line")], DeviceContext::numbered(2));
        let numbers = |p: &DevicePage| {
            let number = |d: Device| match d.kind {
                DeviceKind::Soundmodem(s) => s.number,
                k => panic!("{k:?}"),
            };
            p.devices().into_iter().map(number).collect::<Vec<_>>()
        };
        // the first one moves to the card of the second
        page.entries[0].device = of("Line");
        page.number_soundmodem(0);
        assert_eq!(numbers(&page), [2, 0]);
    }

    /// CI-V is offered for a core that keys that way, and where it is set; its addresses and
    /// speed take the place of the hint.
    #[test]
    fn the_soundmodem_dialog_keys_over_civ() {
        let build = crate::forms::by_name(soundmodem::FORM).expect("form");
        let hardware = Hardware { civ_ptt: true, ..NO_HARDWARE.clone() };
        let shown = |hardware| Shown {
            class: DeviceClass::Soundmodem,
            status: String::new(),
            state: None,
            view: None,
            hardware,
            channels: Vec::new(),
        };
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let mut s = SoundmodemSettings::default();
        s.show(&mut form, &shown(&NO_HARDWARE));
        assert_eq!(items(&form, soundmodem::PTT).len(), 4);
        s.show(&mut form, &shown(&hardware));
        assert_eq!(items(&form, soundmodem::PTT)[4], "CI-V");
        let visible = |form: &Control, name: &str| form.find(name).expect("control").visible;
        assert!(visible(&form, soundmodem::HINT) && !visible(&form, soundmodem::CIV_ADDRESS));
        set_selected(&mut form, soundmodem::PTT, Some(4));
        soundmodem_ptt_changed(&mut form);
        assert!(!visible(&form, soundmodem::HINT) && visible(&form, soundmodem::CIV_ADDRESS));
        assert_eq!(text(&form, soundmodem::CIV_ADDRESS).as_deref(), Some("A4"));
        assert_eq!(text(&form, soundmodem::CIV_OWN).as_deref(), Some("E0"));
        set_text(&mut form, soundmodem::PTT_PORT, "COM7");
        set_text(&mut form, soundmodem::CIV_ADDRESS, "94h");
        // (a control code of CI-V is no address)
        set_text(&mut form, soundmodem::CIV_OWN, "FD");
        set_selected(&mut form, soundmodem::CIV_BAUD, Some(6));
        s.read(&form, DeviceClass::Soundmodem, &hardware);
        let civ = config::CivSettings { address: 0x94, own: 0xE0, baudrate: 115200 };
        assert_eq!((s.ptt, s.civ.as_ref()), (config::PttMethod::None, Some(&civ)));
        let kind = DeviceKind::Soundmodem(s.clone());
        let Some(crate::ports::DeviceSpec::Tnc(_, p)) = crate::setup::device_spec(&kind) else {
            panic!("no soundmodem");
        };
        let ptt = &p.sound.as_ref().expect("sound").ptt;
        assert_eq!((ptt.kind, ptt.port.as_str()), (devices::ptt::PttKind::Civ, "COM7"));
        assert_eq!((ptt.civ.address, ptt.civ.baudrate), (0x94, 115200));
        // set already: offered whatever the core says, and taken back with another PTT
        s.show(&mut form, &shown(&NO_HARDWARE));
        assert_eq!(selected(&form, soundmodem::PTT), Some(4));
        set_selected(&mut form, soundmodem::PTT, Some(1));
        s.read(&form, DeviceClass::Soundmodem, &NO_HARDWARE);
        assert_eq!((s.ptt, s.civ), (config::PttMethod::Rts, None));
    }

    /// The Direwolf dialog has the start of Direwolf, the other TNCs do not; what is typed
    /// goes to the device, which starts the program only when asked to.
    #[test]
    fn the_direwolf_dialog_keeps_the_start_of_direwolf() {
        let build = crate::forms::by_name(tnc::FORM).expect("form");
        let fonts = crate::resources::fonts();
        let shown = |class| Shown {
            class,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
            channels: Vec::new(),
        };
        let start_controls =
            [tnc::START_PROGRAM, tnc::PROGRAM_LABEL, tnc::PROGRAM, tnc::CONFIG_FILE_LABEL];
        let mut form = build(i18n::Language::German, &fonts);
        TncSettings::default().show(&mut form, &shown(DeviceClass::Kiss));
        for name in start_controls.iter().chain([&tnc::CONFIG_FILE]) {
            assert!(!form.find(name).expect("control").visible, "{name} with KISS");
        }

        let mut form = build(i18n::Language::German, &fonts);
        let mut d = DirewolfSettings::default();
        d.show(&mut form, &shown(DeviceClass::Direwolf));
        for name in start_controls.iter().chain([&tnc::CONFIG_FILE]) {
            assert!(form.find(name).expect("control").visible, "{name} with Direwolf");
        }
        assert!(!checked(&form, tnc::START_PROGRAM).expect("start"));
        assert_eq!(text(&form, tnc::PROGRAM).as_deref(), Some("direwolf"));
        let spec = |d: &DirewolfSettings| match crate::setup::device_spec(&DeviceKind::Direwolf(
            d.clone(),
        )) {
            Some(crate::ports::DeviceSpec::Tnc(_, p)) => p,
            _ => panic!("no TNC"),
        };
        assert_eq!(spec(&d).launch, None, "not started unless asked to");

        set_checked(&mut form, tnc::START_PROGRAM, true);
        set_text(&mut form, tnc::PROGRAM, " C:\\Direwolf\\direwolf.exe ");
        set_text(&mut form, tnc::CONFIG_FILE, "C:\\Direwolf\\direwolf.conf");
        d.read(&form, DeviceClass::Direwolf, &NO_HARDWARE);
        assert!(d.start);
        let launch = devices::launch::Launch {
            program: "C:\\Direwolf\\direwolf.exe".into(),
            config: "C:\\Direwolf\\direwolf.conf".into(),
        };
        assert_eq!(spec(&d).launch, Some(launch));
        // another program starts the device again
        let mut e = d.clone();
        e.config_file.clear();
        let kind = DeviceKind::Direwolf(d.clone());
        assert!(needs_restart(&kind, &DeviceKind::Direwolf(e)));
    }
}

#[cfg(test)]
mod ax25_page_tests {
    use super::*;
    use ax25::Version;

    /// The AX.25 page shows the default version when the text sets none and stores it only
    /// when it is chosen otherwise; the maxframe of modulo 128 is kept within 1..127.
    #[test]
    fn version_and_maxframe_of_modulo_128() {
        let build = crate::forms::by_name(axudp::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let stored = ax25::DEFAULT_PARAMS_TEXT;
        show_ax25(&mut form, stored);
        assert_eq!(selected(&form, ax25_page::VERSION), Some(1));
        assert_eq!(text(&form, ax25_page::MAX_FRAME_EXT).as_deref(), Some("32"));
        assert_eq!(items(&form, ax25_page::VERSION).len(), 3);
        // unchanged: the text stays as it was
        assert_eq!(read_ax25(&form, stored), stored);
        // version 2.0 and a window of 200 (limited to 127)
        set_selected(&mut form, ax25_page::VERSION, Some(0));
        set_text(&mut form, ax25_page::MAX_FRAME_EXT, "200");
        let text = read_ax25(&form, stored);
        let p = ax25::Params::parse(&text);
        assert_eq!((p.version, p.max_frame_ext), (Some(Version::V20), 127));
        // shown again, then back to the default: stored as chosen, since it was set
        show_ax25(&mut form, &text);
        assert_eq!(selected(&form, ax25_page::VERSION), Some(0));
        set_selected(&mut form, ax25_page::VERSION, Some(1));
        let p = ax25::Params::parse(&read_ax25(&form, &text));
        assert_eq!(p.version, Some(Version::Accept));
    }

    /// The shortest outage (@L, in 10 ms) is shown in seconds; a value that is no whole
    /// second stays as long as the field is not changed.
    #[test]
    fn shortest_outage_in_seconds() {
        let build = crate::forms::by_name(axudp::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let stored = format!("{}\n@L 1250", ax25::DEFAULT_PARAMS_TEXT);
        show_ax25(&mut form, &stored);
        assert_eq!(text(&form, ax25_page::MIN_OUTAGE).as_deref(), Some("12"));
        let p = ax25::Params::parse(&read_ax25(&form, &stored));
        assert_eq!(p.min_outage, 12_500);
        set_text(&mut form, ax25_page::MIN_OUTAGE, "5000");
        let p = ax25::Params::parse(&read_ax25(&form, &stored));
        assert_eq!(p.min_outage, 3_600_000);
        set_text(&mut form, ax25_page::MIN_OUTAGE, "0");
        let p = ax25::Params::parse(&read_ax25(&form, &stored));
        assert_eq!(p.min_outage, 0);
    }
}
