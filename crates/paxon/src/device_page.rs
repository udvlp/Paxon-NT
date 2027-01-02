//! The device page of the settings dialog with its dialogs: adding a device, the settings of
//! each kind of device and what applying the page does to the running devices.
//!
//! The page keeps the devices as the dialog shows them; each knows the port it runs as in the
//! core (none while added and not applied) and its settings as last applied. Applying gives the
//! settings of the devices in their new order and the commands for the core.
//!
//! The settings have PaxNet, the node, among the devices as well: it has a port of its own. The
//! page does not list it (`app::node_dlg` is its window), but keeps its place and tells it of
//! channels renamed.

use portable::time::Instant;
use std::collections::BTreeMap;

use crate::status_text::StatusText;
use config::{
    AddonSettings, AgwpeSettings, AxipSettings, AxudpSettings, AxudpUsersSettings, Device,
    DeviceKind, DirewolfSettings, FlexnetSettings, HostmodeSerialSettings, IpkissSettings,
    KissChecksum, NodeSettings, PactorSettings, PaxonSettings, Pr430Settings, SoundmodemSettings,
    Tnc7multiSettings, TncSettings,
};
use devices::pr430;
use paxcore::{
    Calibration, DeviceStatus, ExtensionInfo, Hardware, PortId, RadioId, SignalStats, TestSignal,
};
use paxon_addon::description::{Description, Setting, Value};
use widgets::lists::{self, Row, RowCheck};
use widgets::widget::{DialogResult, Kind};
use widgets::{Control, Fonts};

use crate::controls::{
    checked, combo_text, items, memo_lines, parse_clamped, read_number, selected, set_caption,
    set_checked, set_enabled, set_items, set_memo_lines, set_selected, set_text, set_visible, text,
    update_items,
};
use crate::dialogs::{MsgButton, message_box};
use crate::forms::add_device::id as add_dev;
use crate::forms::addon_device::id as addon;
use crate::forms::agwpe_device::id as agwpe;
use crate::forms::ax25_page;
use crate::forms::axip_device::id as axip;
use crate::forms::axudp_device::id as axudp;
use crate::forms::axudp_users_device::id as users;
use crate::forms::device_name;
use crate::forms::devices::id as dev;
use crate::forms::flexnet_device::id as flexnet;
use crate::forms::hostmode_device::id as hostmode;
use crate::forms::ipkiss_device::id as ipkiss;
use crate::forms::message_box::id as msg_box;
use crate::forms::node_device::id as node;
use crate::forms::pactor_device::id as pactor;
use crate::forms::paxon_device::id as paxon_port;
use crate::forms::pr430_device::id as pr430_form;
use crate::forms::soundmodem_device::id as soundmodem;
use crate::forms::tnc_device::id as tnc;
use crate::forms::tnc7multi_device::id as tnc7;

/// The most devices the page holds.
pub const MAX_DEVICES: usize = 32;

/// The name of the list view of the page.
pub const LIST: &str = dev::DEVICE_LIST;

/// The baud rates offered for KISS, 6PACK and SRP.
const TNC_BAUDRATES: [u32; 8] = [1200, 4800, 9600, 19200, 38400, 57600, 115200, 230400];

/// The baud rate of a new SRP device: a TNC2 takes no more without a change to its hardware.
const SRP_BAUDRATE: u32 = 19200;

/// The baud rates offered for a TNC7multi, those of its driver.
const TNC7MULTI_BAUDRATES: [u32; 7] = [19200, 38400, 57600, 115200, 230400, 460_800, 921_600];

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
    Axip,
    Axudp,
    AxudpUsers,
    Direwolf,
    Hostmode,
    Ipkiss,
    Kiss,
    Flexnet,
    Node,
    Paxon,
    Pactor,
    Pr430,
    Soundmodem,
    Srp,
    Tnc7multi,
    Addon,
}

impl DeviceClass {
    /// The kinds, sorted by name.
    pub const ALL: [DeviceClass; 19] = [
        DeviceClass::Sixpack,
        DeviceClass::Aatis,
        DeviceClass::Agwpe,
        DeviceClass::Axip,
        DeviceClass::Axudp,
        DeviceClass::AxudpUsers,
        DeviceClass::Hostmode,
        DeviceClass::Ipkiss,
        DeviceClass::Kiss,
        DeviceClass::Direwolf,
        DeviceClass::Node,
        DeviceClass::Paxon,
        DeviceClass::Flexnet,
        DeviceClass::Pr430,
        DeviceClass::Pactor,
        DeviceClass::Soundmodem,
        DeviceClass::Srp,
        DeviceClass::Tnc7multi,
        DeviceClass::Addon,
    ];

    /// Whether the add dialog offers the kind for a core on `system` (as
    /// [`Hardware::system`] names it): FlexNet only on Windows, none the core does not know
    /// (`unknown`, [`DeviceContext::unknown`]), not PaxNet, which has a window of its own.
    pub fn offered(self, system: &str, unknown: &[DeviceClass]) -> bool {
        !unknown.contains(&self)
            && self != DeviceClass::Node
            && (self != DeviceClass::Flexnet || system == "windows")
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
            DeviceKind::Axip(_) => DeviceClass::Axip,
            DeviceKind::Ipkiss(_) => DeviceClass::Ipkiss,
            DeviceKind::Axudp(_) => DeviceClass::Axudp,
            DeviceKind::AxudpUsers(_) => DeviceClass::AxudpUsers,
            DeviceKind::Flexnet(_) => DeviceClass::Flexnet,
            DeviceKind::Node(_) => DeviceClass::Node,
            DeviceKind::Paxon(_) => DeviceClass::Paxon,
            DeviceKind::HostmodeSerial(_) => DeviceClass::Hostmode,
            DeviceKind::Pactor(_) => DeviceClass::Pactor,
            DeviceKind::Pr430(_) => DeviceClass::Pr430,
            DeviceKind::Soundmodem(_) => DeviceClass::Soundmodem,
            DeviceKind::Addon(_) => DeviceClass::Addon,
            DeviceKind::Srp(_) => DeviceClass::Srp,
            DeviceKind::Tnc7multi(_) => DeviceClass::Tnc7multi,
        }
    }

    /// The name of the kind, as the lists show it (the same in every language, but for KISS, the
    /// user access, the port of another Paxon and the extensions).
    pub fn name(self) -> &'static str {
        match self {
            DeviceClass::Sixpack => "6PACK",
            DeviceClass::Aatis => "AATiS",
            DeviceClass::Agwpe => "AGWPE",
            DeviceClass::Axip => "AXIP",
            DeviceClass::Axudp => "AXUDP",
            DeviceClass::AxudpUsers => i18n::device::AXUDP_USERS.text(),
            DeviceClass::Direwolf => i18n::device::KISS_TCP.text(),
            DeviceClass::Hostmode => "Hostmode",
            DeviceClass::Pactor => "SCS PACTOR/PR",
            DeviceClass::Ipkiss => "IPKISS",
            DeviceClass::Kiss => i18n::device::KISS_SERIAL.text(),
            DeviceClass::Flexnet => "PC/FlexNet",
            DeviceClass::Node => "PaxNet",
            DeviceClass::Paxon => i18n::device::PAXON.text(),
            DeviceClass::Pr430 => "PR430",
            DeviceClass::Soundmodem => "Soundmodem",
            DeviceClass::Addon => i18n::device::ADDON.text(),
            DeviceClass::Srp => "SRP",
            DeviceClass::Tnc7multi => "TNC7multi",
        }
    }

    /// What the kind is for and what it needs, as the add dialog says it; none for PaxNet, which
    /// is not offered there, and for the extensions, which have texts of their own.
    pub fn about(self) -> Option<i18n::Id> {
        use i18n::form::add_device as t;
        Some(match self {
            DeviceClass::Sixpack => t::ABOUT_SIXPACK,
            DeviceClass::Aatis => t::ABOUT_AATIS,
            DeviceClass::Agwpe => t::ABOUT_AGWPE,
            DeviceClass::Axip => t::ABOUT_AXIP,
            DeviceClass::Axudp => t::ABOUT_AXUDP,
            DeviceClass::AxudpUsers => t::ABOUT_AXUDP_USERS,
            DeviceClass::Direwolf => t::ABOUT_KISS_TCP,
            DeviceClass::Hostmode => t::ABOUT_HOSTMODE,
            DeviceClass::Pactor => t::ABOUT_PACTOR,
            DeviceClass::Ipkiss => t::ABOUT_IPKISS,
            DeviceClass::Kiss => t::ABOUT_KISS,
            DeviceClass::Flexnet => t::ABOUT_FLEXNET,
            DeviceClass::Paxon => t::ABOUT_PAXON,
            DeviceClass::Pr430 => t::ABOUT_PR430,
            DeviceClass::Soundmodem => t::ABOUT_SOUNDMODEM,
            DeviceClass::Srp => t::ABOUT_SRP,
            DeviceClass::Tnc7multi => t::ABOUT_TNC7MULTI,
            DeviceClass::Node | DeviceClass::Addon => return None,
        })
    }

    /// A new device of the kind with its default settings.
    pub fn new_device(self) -> DeviceKind {
        match self {
            DeviceClass::Sixpack => DeviceKind::Sixpack(TncSettings::sixpack()),
            DeviceClass::Aatis => DeviceKind::Aatis(TncSettings::default()),
            DeviceClass::Agwpe => DeviceKind::Agwpe(AgwpeSettings::default()),
            DeviceClass::Axip => DeviceKind::Axip(AxipSettings::default()),
            DeviceClass::Axudp => DeviceKind::Axudp(AxudpSettings::default()),
            DeviceClass::AxudpUsers => DeviceKind::AxudpUsers(AxudpUsersSettings::default()),
            DeviceClass::Direwolf => DeviceKind::Direwolf(DirewolfSettings::default()),
            DeviceClass::Hostmode => DeviceKind::HostmodeSerial(HostmodeSerialSettings::default()),
            DeviceClass::Pactor => DeviceKind::Pactor(PactorSettings::default()),
            DeviceClass::Ipkiss => DeviceKind::Ipkiss(IpkissSettings::default()),
            DeviceClass::Kiss => DeviceKind::Kiss(TncSettings::default()),
            DeviceClass::Flexnet => DeviceKind::Flexnet(FlexnetSettings::default()),
            DeviceClass::Node => DeviceKind::Node(NodeSettings::default()),
            DeviceClass::Paxon => DeviceKind::Paxon(PaxonSettings::default()),
            DeviceClass::Pr430 => DeviceKind::Pr430(Pr430Settings::default()),
            DeviceClass::Soundmodem => DeviceKind::Soundmodem(SoundmodemSettings::default()),
            DeviceClass::Addon => DeviceKind::Addon(AddonSettings::default()),
            DeviceClass::Srp => {
                DeviceKind::Srp(TncSettings { baudrate: SRP_BAUDRATE, ..TncSettings::default() })
            }
            DeviceClass::Tnc7multi => DeviceKind::Tnc7multi(Tnc7multiSettings::default()),
        }
    }

    /// The form of the settings dialog of the kind.
    pub fn form(self) -> &'static str {
        match self {
            DeviceClass::Kiss
            | DeviceClass::Sixpack
            | DeviceClass::Srp
            | DeviceClass::Aatis
            | DeviceClass::Direwolf => tnc::FORM,
            DeviceClass::Agwpe => agwpe::FORM,
            DeviceClass::Axip => axip::FORM,
            DeviceClass::Ipkiss => ipkiss::FORM,
            DeviceClass::Axudp => axudp::FORM,
            DeviceClass::AxudpUsers => users::FORM,
            DeviceClass::Flexnet => flexnet::FORM,
            DeviceClass::Node => node::FORM,
            DeviceClass::Paxon => paxon_port::FORM,
            DeviceClass::Hostmode => hostmode::FORM,
            DeviceClass::Pactor => pactor::FORM,
            DeviceClass::Pr430 => pr430_form::FORM,
            DeviceClass::Soundmodem => soundmodem::FORM,
            DeviceClass::Addon => addon::FORM,
            DeviceClass::Tnc7multi => tnc7::FORM,
        }
    }
}

/// What the program knows about a port, as the page shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PortView {
    pub status: Option<DeviceStatus>,
    /// The status text, e.g. "Bereit - host:port".
    pub text: String,
    /// What the device says beyond its status ("host:port").
    pub detail: String,
    /// The radio ports of a link device (handle, name).
    pub radio: Vec<(RadioId, String)>,
    /// How the soundmodem receives, while a window shows it.
    pub signal: Option<SignalStats>,
    /// The port of another Paxon: how the device there is calibrated.
    pub calibration: Calibration,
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
    /// The core takes numbers for the ports of PaxNet ([`paxcore::CoreLink::numbers_ports`]).
    pub numbers_ports: bool,
    /// The radio channels of the running devices with layer 2 of their own on which PaxNet can
    /// work, if the core knows how ([`paxcore::CoreLink::has_node_link_ports`]).
    pub access_channels: Vec<(PortId, paxcore::PortInfo)>,
    /// It keeps a name for every device ([`paxcore::CoreLink::names_devices`]).
    pub names_devices: bool,
    /// It lends its ports to other Paxons ([`paxcore::CoreLink::lends_ports`]).
    pub lends_ports: bool,
    /// Its soundmodem sends test signals ([`paxcore::CoreLink::sends_test_signals`]).
    pub test_signals: bool,
    /// It checks its ports ([`paxcore::CoreLink::checks_ports`]).
    pub checks_ports: bool,
    /// It tunes a transceiver while its port runs ([`paxcore::CoreLink::tunes_radios`]).
    pub tunes_radios: bool,
    /// A TNC takes another channel access while its port runs
    /// ([`paxcore::CoreLink::sets_channel_access`]).
    pub sets_access: bool,
    /// Until when each port calibrates that this window has started a calibration on.
    pub calibrations: BTreeMap<PortId, Instant>,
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
    sound_emphasis: false,
    robust_packet: false,
    user_login: false,
    cm108: Vec::new(),
    extensions: Vec::new(),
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
            numbers_ports: true,
            access_channels: Vec::new(),
            names_devices: true,
            lends_ports: true,
            test_signals: true,
            checks_ports: true,
            tunes_radios: true,
            sets_access: true,
            calibrations: BTreeMap::new(),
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
    /// The links of the port use these layer 2 parameters.
    SetParams { port: PortId, params: ax25::Params },
    /// New init commands for the hostmode TNC of the port.
    SetInit { port: PortId, lines: Vec<String> },
    /// New deinit commands for the hostmode TNC of the port.
    SetDeinit { port: PortId, lines: Vec<String> },
    /// A new keepalive time of the running AXUDP or AXIP port.
    SetKeepalive { port: PortId, seconds: u32 },
    /// The transceiver of the running port is tuned anew.
    SetRadio { port: PortId, radio: config::RadioSetting },
    /// A new channel access of the running TNC or soundmodem of the port.
    SetAccess { port: PortId, access: config::ChannelAccess },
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
    /// Lent to another Paxon as last applied.
    lent: bool,
    /// The parameter column of the list.
    param_text: String,
}

impl Entry {
    fn is_node(&self) -> bool {
        matches!(self.device.kind, DeviceKind::Node(_))
    }

    /// The device is `now` in the settings; what is changed here and not applied stays.
    fn follow(&mut self, now: &Entry) {
        let mut e = now.clone();
        if self.applied.as_ref() != Some(&self.device.kind) {
            e.device.kind = self.device.kind.clone();
            e.changed = self.changed;
        }
        if self.device.disabled == self.started {
            e.device.disabled = self.device.disabled;
        }
        if self.device.is_lent() != self.lent {
            e.device.lent = self.device.lent;
        }
        e.param_text = std::mem::take(&mut self.param_text);
        *self = e;
    }
}

/// The channel the node can work on with the device `kind`.
fn channel_of(kind: &DeviceKind) -> Option<paxcore::PortInfo> {
    crate::specs::device_spec(kind).map(|s| s.info())
}

/// A dialog of the page that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceModal {
    /// The add dialog with these kinds in its list.
    Add(Vec<Offer>),
    /// "Gerät wirklich entfernen?" for this device.
    Remove(usize),
    /// The settings dialog of this device.
    Properties(usize),
    /// A message only.
    Message,
}

/// How a device calibrates.
#[derive(Clone, Debug)]
enum Calibrates {
    Tnc,
    /// With one of the test signals of its mode.
    Soundmodem(Vec<TestSignal>),
}

/// What the button "Calibrate" does with the device selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrateClick {
    Tnc {
        port: PortId,
        /// false: it stops.
        start: bool,
    },
    /// The menu with the test signals of a soundmodem.
    TestMenu,
    StopTest(PortId),
}

#[derive(Clone, Debug, Default)]
pub struct DevicePage {
    /// The devices in their order, the node among them (not in the list).
    entries: Vec<Entry>,
    /// Removed and not applied; those started still run.
    deleted: Vec<Entry>,
    /// The ports of the devices in the order the settings have them.
    order: Vec<PortId>,
    next_port: PortId,
    views: BTreeMap<PortId, PortView>,
    /// The devices of the computer of the core, for the lists of the device dialogs.
    hardware: Hardware,
    /// The kinds of device the core does not know.
    unknown: Vec<DeviceClass>,
    /// The core takes numbers for the ports of PaxNet.
    numbers_ports: bool,
    /// [`DeviceContext::access_channels`]
    access_channels: Vec<(PortId, paxcore::PortInfo)>,
    /// It keeps a name for every device.
    names_devices: bool,
    /// It lends its ports.
    pub(crate) lends_ports: bool,
    /// Lending and the port of another Paxon are offered ([`config::Experiment::LendPorts`]).
    pub(crate) lending: bool,
    /// Its soundmodem sends test signals.
    test_signals: bool,
    /// It checks its ports.
    checks_ports: bool,
    tunes_radios: bool,
    sets_access: bool,
    /// The channels that got another name when the page was last applied: the names before and
    /// now ([`paxcore::PortInfo::node_id`]).
    renamed: Vec<(String, String)>,
    /// Until when each port calibrates.
    calibrations: BTreeMap<PortId, Instant>,
    /// What the open TNC dialog has taken over from the devices on its serial port.
    taken_over: Option<TakenOver>,
}

/// The fields of the TNC dialog that follow the other devices on its serial port.
#[derive(Clone, Debug, PartialEq)]
struct LineFields {
    baudrate: String,
    rts_cts: bool,
    number: String,
}

impl LineFields {
    fn of(dialog: &Control) -> LineFields {
        LineFields {
            baudrate: combo_text(dialog, tnc::BAUD_RATE),
            rts_cts: checked(dialog, tnc::RTS_CTS).unwrap_or_default(),
            number: text(dialog, tnc::KISS_PORT).unwrap_or_default(),
        }
    }
}

/// The fields of the TNC dialog before and after they followed the devices on a port.
#[derive(Clone, Debug)]
struct TakenOver {
    before: LineFields,
    after: LineFields,
}

impl TakenOver {
    /// The fields as they were before; what the user has changed since stays.
    fn undo(self, dialog: &mut Control) {
        let (now, TakenOver { before, after }) = (LineFields::of(dialog), self);
        if now.baudrate == after.baudrate {
            set_text(dialog, tnc::BAUD_RATE, &before.baudrate);
        }
        if now.rts_cts == after.rts_cts {
            set_checked(dialog, tnc::RTS_CTS, before.rts_cts);
        }
        if now.number == after.number {
            set_text(dialog, tnc::KISS_PORT, &before.number);
        }
    }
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

/// The parameter column of a TNC7multi: the port and the speed on the air.
fn tnc7multi_text(t: &Tnc7multiSettings) -> String {
    if t.port.is_empty() { "-".into() } else { format!("{}, {} Bd", t.port, t.rate) }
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
pub(crate) fn mhz_text(hz: u32) -> String {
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
pub(crate) fn parse_mhz(text: &str) -> Option<u32> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Some(0);
    }
    let mhz: f64 = t.parse().ok().filter(|v: &f64| v.is_finite())?;
    let hz = ((mhz * 1e6 / 12_500.0).round() * 12_500.0) as u32;
    config::pr430_takes(hz).then_some(hz)
}

/// A shift as the PR430 dialog lists it: "0.0", "+1.6", "-7.6".
pub(crate) fn shift_text(shift: i32) -> String {
    if shift == 0 {
        return "0.0".into();
    }
    let steps = shift.unsigned_abs() / 100_000;
    let sign = if shift < 0 { '-' } else { '+' };
    format!("{sign}{}.{}", steps / 10, steps % 10)
}

/// The shifts of the PR430 dialog: the usual ones, and `current` if it is
/// another one.
pub(crate) fn shift_values(current: i32) -> Vec<i32> {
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
    match crate::specs::device_spec(&DeviceKind::Soundmodem(s.clone())) {
        Some(crate::specs::DeviceSpec::Tnc(_, p)) => devices::soundmodem::ready_text(&p),
        _ => "-".into(),
    }
}

/// What the add dialog offers: a kind of device, or one of the extensions the core has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    Class(DeviceClass),
    Addon { id: String, name: String },
}

impl Offer {
    fn addon(e: &ExtensionInfo) -> Offer {
        Offer::Addon { id: e.id.clone(), name: extension_name(e).to_string() }
    }

    fn name(&self) -> &str {
        match self {
            Offer::Class(c) => c.name(),
            Offer::Addon { name, .. } => name,
        }
    }

    /// What it is for and what it needs.
    fn about(&self, hardware: &Hardware) -> String {
        match self {
            Offer::Class(c) => c.about().map(|t| t.text().to_string()).unwrap_or_default(),
            Offer::Addon { id, .. } => extension_about(hardware, id),
        }
    }

    fn new_device(&self) -> DeviceKind {
        match self {
            Offer::Class(c) => c.new_device(),
            Offer::Addon { id, .. } => {
                DeviceKind::Addon(AddonSettings { extension: id.clone(), ..Default::default() })
            }
        }
    }
}

/// The extension `id` of the core's computer.
fn extension<'a>(hardware: &'a Hardware, id: &str) -> Option<&'a ExtensionInfo> {
    hardware.extensions.iter().find(|e| e.id == id)
}

/// The name of an extension: that of its folder if it cannot be used.
fn extension_name(e: &ExtensionInfo) -> &str {
    e.description.as_ref().map_or(&e.id, |d| &d.name)
}

/// What the extension `id` is, or why it cannot be used.
fn extension_about(hardware: &Hardware, id: &str) -> String {
    let found = extension(hardware, id);
    match (found.and_then(|e| e.description.as_ref()), found) {
        (Some(d), _) => {
            format!("{} ({} {})", d.text.in_language(i18n::language().code()), d.name, d.version)
        }
        (None, Some(e)) => e.fault.clone(),
        (None, None) if id.is_empty() => i18n::device::ADDON_NONE.text().to_string(),
        (None, None) => i18n::tr!(i18n::device::ADDON_MISSING, id),
    }
}

/// The parameters of an extension: the recording device and what is chosen.
fn addon_text(v: &AddonSettings, hardware: &Hardware) -> String {
    let input = if v.input.is_empty() { "default" } else { &v.input };
    let side = if v.input_channel == config::SoundChannel::Right { " (R)" } else { "" };
    let mut text = format!("{input}{side}");
    if let Some(d) = extension(hardware, &v.extension).and_then(|e| e.description.as_ref()) {
        let values = d.values(&v.values);
        for s in &d.settings {
            let Value::Choice { choices } = &s.value else { continue };
            if let Some(c) = choices.iter().find(|c| Some(&c.value) == values.get(&s.key)) {
                text = format!("{text}, {}", c.label.in_language(i18n::language().code()));
            }
        }
    }
    text
}

/// The parameters of AXUDP: the other station's address "host:port".
fn axudp_text(a: &AxudpSettings) -> String {
    let address = devices::tnc::tcp_address(&a.host, a.remote_port.clamp(1, 65535) as u16);
    if address.is_empty() { "-".into() } else { address }
}

/// The parameters of the user access: its UDP port.
fn users_text(a: &AxudpUsersSettings) -> String {
    i18n::tr!(i18n::device::UDP_PORT, a.local_port)
}

/// The parameters of AXIP: the other station's address.
fn axip_text(a: &AxipSettings) -> String {
    let address = a.host.trim();
    if address.is_empty() { "-".into() } else { address.into() }
}

/// The parameters of IPKISS: the address of the radio port of the TNC.
fn ipkiss_text(i: &IpkissSettings) -> String {
    let address = i.host.trim();
    if address.is_empty() { "-".into() } else { address.into() }
}

/// The parameters of the port of another Paxon: its name there.
fn paxon_text(p: &PaxonSettings) -> String {
    if p.port.is_empty() { "-".into() } else { p.port.clone() }
}

/// The name of a device in its settings dialog; `known`: the core keeps it for this kind.
fn show_name(form: &mut Control, kind: &DeviceKind, known: bool) {
    set_text(form, device_name::NAME, kind.name().unwrap_or_default());
    for name in [device_name::NAME_LABEL, device_name::NAME] {
        set_enabled(form, name, known);
    }
}

/// The name typed in the settings dialog of a device.
fn read_name(dialog: &Control, kind: &mut DeviceKind) {
    if let (Some(name), Some(typed)) = (kind.name_mut(), text(dialog, device_name::NAME)) {
        *name = typed.trim().to_string();
    }
}

/// The keepalive time of an AXUDP or AXIP device; None for other devices.
fn keepalive(k: &DeviceKind) -> Option<u32> {
    match k {
        DeviceKind::Axudp(a) => Some(a.keepalive),
        DeviceKind::Axip(a) => Some(a.keepalive),
        _ => None,
    }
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
    // (a modem in the network has no baud rate)
    match devices::tnc::network_address(&h.port) {
        Some(address) => address.to_string(),
        None => format!("{}, {}", h.port, h.baudrate),
    }
}

/// The ports the hostmode dialog offers: COM1..COM255 for a core on Windows, the serial
/// ports of the core's computer elsewhere (USB adapters included), the port of the settings
/// always. The address of a modem in the network ("pxdragon-lan:3000") is typed.
fn hostmode_ports(h: &HostmodeSerialSettings, hardware: &Hardware) -> (Vec<String>, Option<usize>) {
    let windows = core_on_windows(hardware);
    if windows && let Some(n) = crate::specs::com_number(&h.port) {
        let ports = (1..=255).map(|n| format!("COM{n}")).collect();
        return (ports, (1..=255).contains(&n).then(|| n as usize - 1));
    }
    let mut ports = hardware.serial_ports.clone();
    let current = crate::specs::hostmode_port_on(h, windows);
    if !ports.contains(&current) {
        ports.insert(0, current.clone());
    }
    let index = ports.iter().position(|p| *p == current);
    (ports, index)
}

/// The port chosen or typed in the hostmode dialog into the settings: "COMn" with the number as
/// written by Windows (a core on Windows), other names as they are.
fn set_hostmode_port(h: &mut HostmodeSerialSettings, name: &str, hardware: &Hardware) {
    let name = name.trim();
    let windows = core_on_windows(hardware);
    // the unchanged port stays as it is stored (a COM number shown by its name elsewhere)
    if name == crate::specs::hostmode_port_on(h, windows) {
        return;
    }
    match crate::specs::com_number(name) {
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
    let test = stats.and_then(|s| s.bit_errors);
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
        (
            soundmodem::SIGNAL_TEST,
            test.map_or("-".into(), |e| i18n::tr!(t::SIGNAL_TEST, e.errors, e.bits)),
        ),
        (
            soundmodem::SIGNAL_TEST_LAST,
            test.map_or(String::new(), |e| {
                i18n::tr!(t::SIGNAL_TEST_LAST, e.last_errors, e.last_bits)
            }),
        ),
    ];
    // (the page of an extension has not all of them)
    for (name, text) in values {
        if let Some(c) = form.find_mut(name) {
            c.set_caption(&text);
        }
    }
}

impl DevicePage {
    pub fn new(devices: &[Device], ctx: DeviceContext) -> DevicePage {
        let mut page = DevicePage {
            entries: Vec::new(),
            deleted: Vec::new(),
            order: Vec::new(),
            next_port: ctx.next_port,
            views: ctx.views,
            hardware: ctx.hardware,
            unknown: ctx.unknown,
            numbers_ports: ctx.numbers_ports,
            access_channels: ctx.access_channels,
            names_devices: ctx.names_devices,
            lends_ports: ctx.lends_ports,
            lending: false,
            test_signals: ctx.test_signals,
            checks_ports: ctx.checks_ports,
            tunes_radios: ctx.tunes_radios,
            sets_access: ctx.sets_access,
            renamed: Vec::new(),
            calibrations: ctx.calibrations,
            taken_over: None,
        };
        for (i, d) in devices.iter().enumerate() {
            let port = ctx.ports.get(i).copied();
            let mut e = Entry {
                device: d.clone(),
                applied: Some(d.kind.clone()),
                port,
                started: port.is_some() && !d.disabled,
                changed: false,
                lent: d.is_lent(),
                param_text: String::new(),
            };
            e.param_text = page.applied_text(&e);
            page.entries.push(e);
        }
        // the ports of PaxNet keep the numbers they have now, whatever becomes of the devices
        page.number_node();
        page.order = page.ports_in_order();
        page
    }

    /// The ports the devices have, in their order.
    fn ports_in_order(&self) -> Vec<PortId> {
        self.entries.iter().filter_map(|e| e.port).collect()
    }

    /// The devices of the settings as they are now: another window or the core itself may have
    /// changed them since the page was made or applied. What was changed here and is not applied
    /// yet goes over them.
    pub fn follow(&mut self, page: &mut Control, devices: &[Device], ctx: DeviceContext) {
        self.checks_changed(page);
        let before = (self.devices(), self.ports());
        let port = self.selected(page).and_then(|i| self.entries[i].port);
        let from = DevicePage::new(devices, ctx);
        self.take_node(&from);
        let has = |p: PortId, list: &[Entry]| list.iter().any(|e| e.port == Some(p));
        self.deleted.retain(|e| e.port.is_some_and(|p| has(p, &from.entries)));
        // moved here: the devices stay in this order, others come behind them
        let (mine, old) = (self.ports_in_order(), &self.order);
        let in_both = |a: &[PortId], b: &[PortId]| -> Vec<PortId> {
            a.iter().copied().filter(|p| b.contains(p)).collect()
        };
        let moved = in_both(&mine, old) != in_both(old, &mine);
        let (added, mut rest): (Vec<Entry>, Vec<Entry>) =
            std::mem::take(&mut self.entries).into_iter().partition(|e| e.applied.is_none());
        rest.retain(|e| e.port.is_some_and(|p| has(p, &from.entries)));
        for now in &from.entries {
            match rest.iter_mut().find(|e| e.port.is_some() && e.port == now.port) {
                Some(e) => e.follow(now),
                None if now.port.is_some_and(|p| has(p, &self.deleted)) => {}
                None => {
                    if let Some((p, view)) = now.port.and_then(|p| from.views.get_key_value(&p)) {
                        self.views.insert(*p, view.clone());
                    }
                    rest.push(now.clone());
                }
            }
        }
        if !moved {
            rest.sort_by_key(|e| from.entries.iter().position(|now| now.port == e.port));
        }
        // (the node stays the last)
        let at = rest.len() - usize::from(rest.last().is_some_and(Entry::is_node));
        let new = at..at + added.len();
        rest.splice(at..at, added);
        self.entries = rest;
        new.for_each(|i| self.number_soundmodem(i));
        self.order = from.ports_in_order();
        if before != (self.devices(), self.ports()) {
            for i in 0..self.entries.len() {
                self.entries[i].param_text = self.applied_text(&self.entries[i]);
            }
            let row = port.and_then(|p| self.entries.iter().position(|e| e.port == Some(p)));
            self.fill(page);
            if row.is_some() {
                self.select(page, row);
            }
        }
    }

    /// Whether the core takes numbers for the ports of PaxNet.
    pub fn numbers_ports(&self) -> bool {
        self.numbers_ports
    }

    /// The settings `n` of PaxNet have a number for each channel ([`crate::node_form::number_ports`]).
    pub fn number_ports(&self, n: &mut NodeSettings) {
        if self.numbers_ports {
            let all = [self.node_channels(), self.access_channels()].concat();
            crate::node_form::number_ports(n, &all);
        }
    }

    /// The channels without a number get one in the settings of PaxNet, if there is one.
    fn number_node(&mut self) {
        let Some(at) = self.entries.iter().position(Entry::is_node) else { return };
        let DeviceKind::Node(n) = &self.entries[at].device.kind else { return };
        let mut n = n.clone();
        self.number_ports(&mut n);
        self.entries[at].device.kind = DeviceKind::Node(n);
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
        // after "Disabled" and "Ready" the name of the device as set now (a new name needs no
        // restart)
        let name = e.device.kind.name().unwrap_or_default();
        let named = |status: &str| match name {
            "" => status.to_string(),
            name => format!("{status} - {name}"),
        };
        if e.device.disabled && !e.started {
            return named(i18n::device::STATUS_DISABLED.text());
        }
        if self.status(e) == Some(DeviceStatus::Ready) {
            // to whom the port is lent
            if e.lent {
                let detail = self.view(e).map_or("", |v| v.detail.as_str());
                return format!("{}, {detail}", named(DeviceStatus::Ready.text()));
            }
            // (the core tells the name of an AXUDP or AXIP device and of the port of another
            // Paxon, that of its start)
            if matches!(
                e.device.kind,
                DeviceKind::Axudp(_) | DeviceKind::Axip(_) | DeviceKind::Paxon(_)
            ) {
                return named(DeviceStatus::Ready.text());
            }
            // what the device tells besides its parameters, which the list has
            let detail = self.view(e).map_or("", |v| v.detail.as_str());
            if !name.is_empty() {
                let ready = named(DeviceStatus::Ready.text());
                let more = !detail.is_empty() && detail != e.param_text;
                return if more { format!("{ready}, {detail}") } else { ready };
            }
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
            DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Srp(t) => tnc_text(t),
            DeviceKind::Aatis(t) => aatis_text(t),
            DeviceKind::Tnc7multi(t) => tnc7multi_text(t),
            DeviceKind::Pr430(p) => pr430_text(p),
            DeviceKind::Direwolf(d) => direwolf_text(d),
            DeviceKind::Agwpe(a) => agwpe_text(a),
            DeviceKind::HostmodeSerial(h) => self.hostmode_param_text(e, h),
            DeviceKind::Pactor(p) => self.hostmode_param_text(e, &p.modem),
            DeviceKind::Soundmodem(s) => soundmodem_text(s),
            DeviceKind::Addon(v) => addon_text(v, &self.hardware),
            DeviceKind::Axudp(a) => axudp_text(a),
            DeviceKind::AxudpUsers(a) => users_text(a),
            DeviceKind::Axip(a) => axip_text(a),
            DeviceKind::Ipkiss(i) => ipkiss_text(i),
            DeviceKind::Node(n) => node_text(n),
            DeviceKind::Paxon(p) => paxon_text(p),
            DeviceKind::Flexnet(_) => String::new(),
        }
    }

    /// The parameters of a hostmode device: its port, "-" while it is inactive.
    fn hostmode_param_text(&self, e: &Entry, h: &HostmodeSerialSettings) -> String {
        if e.changed || (e.device.disabled && !e.started) {
            return hostmode_text(h);
        }
        let shown = e.applied.as_ref().and_then(DeviceKind::hostmode).unwrap_or(h);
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
        let view =
            self.view(e).filter(|v| e.started && !e.lent && v.status == Some(DeviceStatus::Ready));
        match view.and_then(|v| v.signal.as_ref()) {
            Some(s) => {
                let signal = i18n::tr!(i18n::device::SIGNAL, s.level, s.frames, s.damaged);
                let ready = DeviceStatus::Ready.text();
                match e.device.kind.name() {
                    None | Some("") => format!("{ready} - {signal}"),
                    Some(name) => format!("{ready} - {name}, {signal}"),
                }
            }
            None => self.status_text(e),
        }
    }

    /// The kind of a device as the list shows it: an extension by its name.
    fn kind_name(&self, kind: &DeviceKind) -> String {
        let name = match kind {
            DeviceKind::Addon(v) => extension(&self.hardware, &v.extension).map(extension_name),
            _ => None,
        };
        name.unwrap_or(DeviceClass::of(kind).name()).to_string()
    }

    /// Something is chosen in the dialog of the extension `i`: its hints.
    pub fn addon_changed(&self, i: usize, dialog: &mut Control) {
        let Some(DeviceKind::Addon(v)) = self.entries.get(i).map(|e| &e.device.kind) else {
            return;
        };
        let e = extension(&self.hardware, &v.extension);
        if let Some(d) = e.and_then(|e| e.description.as_ref()) {
            show_addon_hints(dialog, Some(d), &read_addon(dialog, d));
        }
    }

    /// The row of a device; its check box is ticked while the device is not disabled.
    fn row(&self, e: &Entry) -> Row {
        let mut row =
            Row::new([self.kind_name(&e.device.kind), e.param_text.clone(), self.status_cell(e)]);
        row.check = RowCheck::checked(!e.device.disabled);
        row
    }

    /// The check boxes of the list into the devices: a device whose box is cleared is
    /// disabled (it stops when the page is applied), one whose box is ticked is enabled.
    pub fn checks_changed(&mut self, page: &Control) {
        let Some(lv) = page.find_list(LIST) else { return };
        for (e, row) in self.entries.iter_mut().filter(|e| !e.is_node()).zip(&lv.rows) {
            e.device.disabled = !row.check.is_checked();
        }
    }

    /// The devices of the list: all but the node.
    fn listed(&self) -> impl Iterator<Item = (usize, &Entry)> {
        self.entries.iter().enumerate().filter(|(_, e)| !e.is_node())
    }

    /// The row of device `i` in the list; None: the node.
    fn row_of(&self, i: usize) -> Option<usize> {
        self.listed().position(|(at, _)| at == i)
    }

    /// The devices listed, the first selected.
    pub fn fill(&self, page: &mut Control) {
        let rows: Vec<Row> = self.listed().map(|(_, e)| self.row(e)).collect();
        if let Some(lv) = page.find_list_mut(LIST) {
            lv.rows = rows;
            let first = (!lv.rows.is_empty()).then_some(0);
            lists::select_row(lv, first);
            lv.focus = first;
        }
        self.update_buttons(page);
    }

    /// The core's port of the selected device if it runs and can calibrate or send test
    /// signals, and which of both.
    fn calibrates(&self, page: &Control) -> Option<(PortId, Calibrates)> {
        let e = self.entries.get(self.selected(page)?)?;
        let port = e.port.filter(|_| e.started)?;
        // (as the core has it: the mode of a soundmodem)
        let calibration = match e.applied.as_ref()? {
            // (while it works: what is asked for meanwhile would be lost)
            DeviceKind::Paxon(_) => {
                let view = self.views.get(&port);
                view.filter(|v| v.status == Some(DeviceStatus::Ready))?.calibration.clone()
            }
            kind => crate::specs::calibration(kind),
        };
        match calibration {
            Calibration { tnc: true, .. } => Some((port, Calibrates::Tnc)),
            Calibration { signals, .. } if self.test_signals && !signals.is_empty() => {
                Some((port, Calibrates::Soundmodem(signals)))
            }
            _ => None,
        }
    }

    /// What a click on the button does.
    pub fn calibrate_click(&self, page: &Control) -> Option<CalibrateClick> {
        let (port, how) = self.calibrates(page)?;
        let runs = self.calibrations.contains_key(&port);
        Some(match how {
            Calibrates::Tnc => CalibrateClick::Tnc { port, start: !runs },
            Calibrates::Soundmodem(_) if runs => CalibrateClick::StopTest(port),
            Calibrates::Soundmodem(_) => CalibrateClick::TestMenu,
        })
    }

    /// The core's port of the selected soundmodem if it sends `signal`.
    pub fn tests(&self, page: &Control, signal: TestSignal) -> Option<PortId> {
        match self.calibrates(page)? {
            (port, Calibrates::Soundmodem(signals)) if signals.contains(&signal) => Some(port),
            _ => None,
        }
    }

    /// The calibrations and test signals that run now, and until when: the button shows that of
    /// the device selected.
    pub fn set_calibrations(&mut self, page: &mut Control, now: &BTreeMap<PortId, Instant>) {
        self.calibrations.clone_from(now);
        self.update_calibrate(page);
    }

    /// Offers lending and the port of another Paxon, or no longer: then no device is lent any
    /// more, and the ports of other Paxons are removed.
    pub fn offer_lending(&mut self, page: &mut Control, on: bool) {
        self.lending = on;
        if !on {
            for e in &mut self.entries {
                e.device.lent = false;
            }
            let borrowed = |e: &Entry| matches!(e.device.kind, DeviceKind::Paxon(_));
            while let Some(i) = self.entries.iter().position(borrowed) {
                self.remove(page, i);
            }
        }
        self.update_buttons(page);
    }

    /// The core's port of the device selected, to be checked, and what the list says of the
    /// device; it may be switched off.
    pub fn checked(&self, page: &Control) -> Option<(PortId, String)> {
        let e = self.entries.get(self.selected(page)?)?;
        let port = e.port.filter(|_| self.checks_ports && e.applied.is_some())?;
        let class = DeviceClass::of(&e.device.kind).name();
        Some((port, format!("{class} {}", e.param_text).trim().to_string()))
    }

    /// The device selected if its port can be lent.
    fn lendable(&self, page: &Control) -> Option<usize> {
        let i = self.selected(page).filter(|_| self.lends_ports)?;
        self.entries[i].device.kind.can_be_lent().then_some(i)
    }

    /// The device selected is lent to another Paxon, or taken back, once the page is applied.
    pub fn lend_clicked(&mut self, page: &mut Control) {
        if let Some(i) = self.lendable(page) {
            let d = &mut self.entries[i].device;
            d.lent = !d.lent;
            self.update_buttons(page);
        }
    }

    /// The buttons for the device selected.
    pub fn update_buttons(&self, page: &mut Control) {
        use i18n::form::devices as t;
        self.update_calibrate(page);
        let lendable = self.lendable(page);
        let lent = lendable.is_some_and(|i| self.entries[i].device.lent);
        set_caption(page, dev::LEND, if lent { t::TAKE_BACK } else { t::LEND }.text());
        set_enabled(page, dev::LEND, lendable.is_some());
        set_visible(page, dev::LEND, self.lending);
        set_enabled(page, dev::CHECK, self.checked(page).is_some());
        set_visible(page, dev::CHECK, self.checks_ports);
    }

    /// The button starts a calibration or a test signal, or stops the one that runs; grey unless
    /// the device selected runs and can do that. Its menu has the signals of the device.
    fn update_calibrate(&self, page: &mut Control) {
        use i18n::form::devices as t;
        let (port, tests) = match self.calibrates(page) {
            Some((port, Calibrates::Soundmodem(signals))) => (Some(port), signals),
            Some((port, Calibrates::Tnc)) => (Some(port), Vec::new()),
            None => (None, Vec::new()),
        };
        let runs = port.is_some_and(|p| self.calibrations.contains_key(&p));
        let caption = if runs { t::CALIBRATE_STOP } else { t::CALIBRATE };
        set_caption(page, dev::CALIBRATE, caption.text());
        set_enabled(page, dev::CALIBRATE, port.is_some());
        if let Some(button) = page.find_mut(dev::CALIBRATE) {
            for item in button.menus.iter_mut().flat_map(|m| m.items.iter_mut()) {
                item.visible = dev::test_signal(&item.name).is_some_and(|s| tests.contains(&s));
            }
        }
    }

    fn refresh(&self, page: &mut Control, i: usize) {
        let row = self.entries.get(i).map(|e| self.row(e));
        if let (Some(row), Some(at), Some(lv)) = (row, self.row_of(i), page.find_list_mut(LIST))
            && let Some(r) = lv.rows.get_mut(at)
        {
            r.cells = row.cells;
        }
    }

    /// The device selected in the list.
    fn selected(&self, page: &Control) -> Option<usize> {
        let row = page.find_list(LIST).and_then(lists::selected_row)?;
        self.listed().nth(row).map(|(i, _)| i)
    }

    /// Selects device `i` in the list, scrolled into view.
    fn select(&self, page: &mut Control, i: Option<usize>) {
        let row = i.and_then(|i| self.row_of(i));
        if let Some(lv) = page.find_list_mut(LIST) {
            lists::show_row(lv, row);
            lv.focus = row;
        }
        self.update_buttons(page);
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
        if self.listed().count() >= MAX_DEVICES {
            let form = load(msg_box::FORM)?;
            let text = i18n::tr!(i18n::devices::TOO_MANY_DEVICES, MAX_DEVICES);
            let form = message_box(form, "Paxon", &text, &[MsgButton::Ok], fonts);
            return Some((DeviceModal::Message, form));
        }
        let system = core_system(&self.hardware);
        let offers: Vec<Offer> = DeviceClass::ALL
            .into_iter()
            .filter(|c| c.offered(system, &self.unknown))
            .filter(|&c| c != DeviceClass::Paxon || self.lending)
            .flat_map(|c| match c {
                DeviceClass::Addon => self.hardware.extensions.iter().map(Offer::addon).collect(),
                c => vec![Offer::Class(c)],
            })
            .collect();
        let names: Vec<&str> = offers.iter().map(Offer::name).collect();
        let mut form = load(add_dev::FORM)?;
        set_items(&mut form, add_dev::KINDS, &names, Some(0));
        self.add_kind_changed(&offers, &mut form);
        Some((DeviceModal::Add(offers), form))
    }

    /// Another kind selected in the add dialog: what it is for and what it needs.
    pub fn add_kind_changed(&self, offers: &[Offer], dialog: &mut Control) {
        let offer = selected(dialog, add_dev::KINDS).and_then(|i| offers.get(i));
        let about = offer.map(|o| o.about(&self.hardware)).unwrap_or_default();
        set_text(dialog, add_dev::ABOUT, &about);
    }

    /// The add dialog closed: the new device appended and selected, and its settings dialog
    /// (FlexNet has nothing to set but its name). A second FlexNet device is not added: the message why (Paxon
    /// runs one; a removed one still runs until applied).
    pub fn add_closed(
        &mut self,
        page: &mut Control,
        offers: &[Offer],
        dialog: &Control,
        ok: bool,
        load: &dyn Fn(&str) -> Option<Control>,
        fonts: &Fonts,
    ) -> Option<(DeviceModal, Control)> {
        if !ok {
            return None;
        }
        let kind = selected(dialog, add_dev::KINDS).and_then(|i| offers.get(i))?.new_device();
        let class = DeviceClass::of(&kind);
        if class == DeviceClass::Flexnet {
            let same = |e: &Entry| DeviceClass::of(&e.device.kind) == class;
            let text = if self.entries.iter().any(same) {
                Some(i18n::devices::FLEXNET_EXISTS.text())
            } else if self.deleted.iter().any(|e| e.started && same(e)) {
                Some(i18n::devices::FLEXNET_REMOVED.text())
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
            device: Device::new(kind),
            applied: None,
            port: None,
            started: false,
            changed: false,
            lent: false,
            param_text: String::new(),
        };
        // (the node stays the last: the numbers of the devices have no gap)
        let i = self.entries.len() - usize::from(self.entries.last().is_some_and(Entry::is_node));
        self.entries.insert(i, e);
        self.number_soundmodem(i);
        let row = self.row(&self.entries[i]);
        if let Some(lv) = page.find_list_mut(LIST) {
            lv.rows.push(row);
        }
        self.select(page, Some(i));
        if class == DeviceClass::Flexnet {
            return None;
        }
        self.properties_clicked(page, load)
    }

    /// "Entfernen" clicked: the question for the selected device.
    pub fn remove_clicked(
        &self,
        page: &Control,
        load: &dyn Fn(&str) -> Option<Control>,
        fonts: &Fonts,
    ) -> Option<(DeviceModal, Control)> {
        let i = self.selected(page)?;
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
        if result == DialogResult::Yes && i < self.entries.len() {
            self.remove(page, i);
        }
    }

    fn remove(&mut self, page: &mut Control, i: usize) {
        let row = self.row_of(i);
        let e = self.entries.remove(i);
        if e.port.is_some() {
            self.deleted.push(e);
        }
        if let (Some(lv), Some(row)) = (page.find_list_mut(LIST), row)
            && row < lv.rows.len()
        {
            lv.rows.remove(row);
        }
        let rest: Vec<usize> = self.listed().map(|(i, _)| i).collect();
        let next = rest.iter().find(|&&at| at >= i).or(rest.last());
        self.select(page, next.copied());
    }

    /// The selected device one place up or down.
    pub fn move_selected(&mut self, page: &mut Control, up: bool) {
        let Some(row) = self.selected(page).and_then(|i| self.row_of(i)) else { return };
        if let Some(to) = if up { row.checked_sub(1) } else { Some(row + 1) } {
            self.move_row(page, row, to);
        }
    }

    /// The device in the row `from` of the list goes to the row `to`, those between move up or
    /// down; it is selected then. The node, which is not listed, keeps its place.
    pub fn move_row(&mut self, page: &mut Control, from: usize, to: usize) {
        let listed: Vec<usize> = self.listed().map(|(i, _)| i).collect();
        let (first, last) = (from.min(to), from.max(to));
        if from == to || last >= listed.len() {
            return;
        }
        let mut steps: Vec<usize> = (first..last).collect();
        if from > to {
            steps.reverse();
        }
        for k in steps {
            self.entries.swap(listed[k], listed[k + 1]);
        }
        if let Some(lv) = page.find_list_mut(LIST)
            && last < lv.rows.len()
        {
            let row = lv.rows.remove(from);
            lv.rows.insert(to, row);
        }
        self.select(page, Some(listed[to]));
    }

    /// The settings dialog of the selected device, filled with its settings.
    pub fn properties_clicked(
        &self,
        page: &Control,
        load: &dyn Fn(&str) -> Option<Control>,
    ) -> Option<(DeviceModal, Control)> {
        let i = self.selected(page)?;
        let e = self.entries.get(i)?;
        let class = DeviceClass::of(&e.device.kind);
        let mut form = load(class.form())?;
        let shown = Shown {
            class,
            status: self.status_text(e),
            state: self.status(e),
            view: self.view(e),
            hardware: &self.hardware,
        };
        dialog_of(&e.device.kind)?.show(&mut form, &shown);
        // (AXUDP and AXIP devices had one before the others)
        let before = matches!(class, DeviceClass::Axudp | DeviceClass::Axip);
        show_name(&mut form, &e.device.kind, self.names_devices || before);
        Some((DeviceModal::Properties(i), form))
    }

    /// The radio channels of devices with layer 2 of their own the node can work on, each with
    /// the place of its device.
    pub fn access_channels(&self) -> Vec<(usize, paxcore::PortInfo)> {
        let place = |port: PortId| self.entries.iter().position(|e| e.port == Some(port));
        let all = self.access_channels.iter();
        all.filter_map(|(port, info)| Some((place(*port)?, info.clone()))).collect()
    }

    /// The channels the node can work on, with the number the monitor shows for each.
    pub fn node_channels(&self) -> Vec<(usize, paxcore::PortInfo)> {
        let all = self.entries.iter().enumerate();
        all.filter_map(|(i, e)| Some((i, channel_of(&e.device.kind)?))).collect()
    }

    fn node_entry(&self) -> Option<&Entry> {
        self.entries.iter().find(|e| e.is_node())
    }

    /// The settings of PaxNet and whether it is switched on; None while it has none.
    pub fn node(&self) -> Option<(&NodeSettings, bool)> {
        let e = self.node_entry()?;
        let DeviceKind::Node(n) = &e.device.kind else { return None };
        Some((n, !e.device.disabled))
    }

    /// The state of PaxNet, as the list shows a device's.
    pub fn node_status(&self) -> String {
        let off = || i18n::device::STATUS_DISABLED.text().to_string();
        self.node_entry().map_or_else(off, |e| self.status_text(e))
    }

    /// What is known about `port` now.
    pub fn set_view(&mut self, port: PortId, view: PortView) {
        self.views.insert(port, view);
    }

    /// PaxNet with the settings `n`, switched on or off, applied at once: what the core is to do
    /// ([`DevicePage::apply`]). The other devices are left alone.
    pub fn put_node(&mut self, n: NodeSettings, on: bool) -> Vec<DeviceOp> {
        let i = self.entries.iter().position(Entry::is_node).unwrap_or_else(|| {
            self.entries.push(Entry {
                device: Device::new(DeviceKind::Node(NodeSettings::default())),
                applied: None,
                port: None,
                started: false,
                changed: false,
                lent: false,
                param_text: String::new(),
            });
            self.entries.len() - 1
        });
        let e = &mut self.entries[i];
        let kind = DeviceKind::Node(n);
        e.changed |= e.device.kind != kind;
        e.device.kind = kind;
        e.device.disabled = !on;
        let (mut ops, mut starts) = (Vec::new(), Vec::new());
        self.apply_device(i, &mut ops, &mut starts);
        ops.append(&mut starts);
        self.show_starting(&ops);
        ops
    }

    /// PaxNet as `from` has it, after its window has applied it: a channel that got another name
    /// in this page and is not applied yet is named so in its settings.
    pub fn take_node(&mut self, from: &DevicePage) {
        self.next_port = self.next_port.max(from.next_port);
        let old = self.entries.iter().position(Entry::is_node);
        let Some(mut node) = from.node_entry().cloned() else {
            if let Some(i) = old {
                self.entries.remove(i);
            }
            return;
        };
        if let Some(port) = node.port
            && let Some(view) = from.views.get(&port)
        {
            self.views.insert(port, view.clone());
        }
        if let DeviceKind::Node(n) = &mut node.device.kind {
            let renamed = self.entries.iter().filter_map(|e| {
                Some((channel_of(e.applied.as_ref()?)?, channel_of(&e.device.kind)?))
            });
            node.changed |= self.rename_ports(n, renamed);
        }
        match old {
            Some(i) => self.entries[i] = node,
            None => self.entries.push(node),
        }
    }

    /// The settings `n` of PaxNet, made with the devices as `before` has them, name the channels
    /// as they are here.
    pub fn follow_channels(&self, n: &mut NodeSettings, before: &DevicePage) {
        let renamed = before.entries.iter().filter_map(|old| {
            let port = old.port?;
            let new = self.entries.iter().find(|e| e.port == Some(port))?;
            Some((channel_of(&old.device.kind)?, channel_of(&new.device.kind)?))
        });
        self.rename_ports(n, renamed);
    }

    /// Channels got other names (`renamed`: the old one, the new one): the settings `n` of PaxNet
    /// name them so. Whether they changed.
    fn rename_ports(
        &self,
        n: &mut NodeSettings,
        renamed: impl Iterator<Item = (paxcore::PortInfo, paxcore::PortInfo)>,
    ) -> bool {
        let mut changed = false;
        for (old, new) in renamed {
            // another device may have the old name (still)
            let id = old.node_id();
            let mut now = self.entries.iter().filter_map(|e| channel_of(&e.device.kind));
            let shared = now.any(|other| other.node_id() == id);
            changed |= paxcore::rename_port(n, &old, &new, shared);
        }
        changed
    }

    /// The port of the soundmodem in row `i` if it runs in the core.
    pub fn class(&self, i: usize) -> Option<DeviceClass> {
        self.entries.get(i).map(|e| DeviceClass::of(&e.device.kind))
    }

    pub fn soundmodem_port(&self, i: usize) -> Option<PortId> {
        let e = self.entries.get(i)?;
        let applied = matches!(e.applied, Some(DeviceKind::Soundmodem(_) | DeviceKind::Addon(_)));
        e.port.filter(|_| e.started && applied)
    }

    /// The ports of the soundmodems that run.
    pub fn soundmodems(&self) -> Vec<PortId> {
        let ready = |i: &usize| self.status(&self.entries[*i]) == Some(DeviceStatus::Ready);
        (0..self.entries.len()).filter(ready).filter_map(|i| self.soundmodem_port(i)).collect()
    }

    /// The devices of the computer of the core: the device dialogs opened from now on list
    /// them ([`DevicePage::update_ports`]: the one open).
    pub fn set_hardware(&mut self, page: Option<&mut Control>, hardware: Hardware) {
        self.hardware = hardware;
        let Some(page) = page else { return };
        // (the names of the extensions are known only now)
        for i in 0..self.entries.len() {
            if matches!(self.entries[i].applied, Some(DeviceKind::Addon(_))) {
                self.entries[i].param_text = self.applied_text(&self.entries[i]);
                self.refresh(page, i);
            }
        }
    }

    /// The serial ports of the computer of the core, as [`DevicePage::set_hardware`].
    pub fn set_serial_ports(&mut self, ports: Vec<String>) {
        self.hardware.serial_ports = ports;
    }

    /// Whether the settings dialog of the device `i` lists serial ports.
    pub fn lists_ports(&self, i: usize) -> bool {
        self.entries.get(i).is_some_and(|e| {
            matches!(
                e.device.kind,
                DeviceKind::Kiss(_)
                    | DeviceKind::Sixpack(_)
                    | DeviceKind::Srp(_)
                    | DeviceKind::Tnc7multi(_)
                    | DeviceKind::Pr430(_)
                    | DeviceKind::HostmodeSerial(_)
                    | DeviceKind::Pactor(_)
                    | DeviceKind::Soundmodem(_)
                    | DeviceKind::Addon(_)
            )
        })
    }

    /// Whether the settings dialog of the device `i` lists sound cards or modems on the USB.
    pub fn lists_cards(&self, i: usize) -> bool {
        self.entries.get(i).is_some_and(|e| {
            matches!(
                e.device.kind,
                DeviceKind::Soundmodem(_) | DeviceKind::Addon(_) | DeviceKind::Aatis(_)
            )
        })
    }

    /// The open settings dialog of the device `i` lists the devices of the computer as they are
    /// now; what was typed or chosen in it stays.
    pub fn update_ports(&self, i: usize, dialog: &mut Control) {
        if let Some(e) = self.entries.get(i)
            && let Some(d) = dialog_of(&e.device.kind)
        {
            d.update_ports(dialog, DeviceClass::of(&e.device.kind), &self.hardware);
        }
    }

    /// The PTT method of the soundmodem dialog changed: its ports and the GPIO.
    pub fn soundmodem_ptt_changed(&self, dialog: &mut Control) {
        soundmodem_ptt_changed(dialog, &self.hardware);
    }

    /// Another serial port in the open TNC dialog of the device `i`: if other devices are on it,
    /// their baud rate and handshake are shown, which all on one port have in common, and the
    /// first number (KISS port, TNC, port of the ring) that none of them has. They go again with
    /// the next port: on the way to "COM10" the dialog passes by "COM1".
    pub fn tnc_port_changed(&mut self, i: usize, dialog: &mut Control) {
        let Some(class) = self.entries.get(i).map(|e| DeviceClass::of(&e.device.kind)) else {
            return;
        };
        if !matches!(class, DeviceClass::Kiss | DeviceClass::Sixpack | DeviceClass::Srp) {
            return;
        }
        if let Some(taken) = self.taken_over.take() {
            taken.undo(dialog);
        }
        let port = devices::tnc::normalize_port_name(&combo_text(dialog, tnc::PORT));
        let others = self.entries.iter().enumerate().filter(|(n, _)| *n != i);
        let others: Vec<&TncSettings> =
            others.filter_map(|(_, e)| on_line(&e.device.kind, &port)).collect();
        let Some(first) = others.first() else { return };
        let before = LineFields::of(dialog);
        set_text(dialog, tnc::BAUD_RATE, &first.baudrate.to_string());
        set_checked(dialog, tnc::RTS_CTS, first.rts_cts);
        let taken = |n: i64| others.iter().any(|t| i64::from(t.kiss_port) == n);
        let max = max_tnc_number(class);
        if taken(read_number(dialog, tnc::KISS_PORT, 0, 0, max))
            && let Some(free) = (0..=max).find(|&n| !taken(n))
        {
            set_text(dialog, tnc::KISS_PORT, &free.to_string());
        }
        self.taken_over = Some(TakenOver { before, after: LineFields::of(dialog) });
    }

    /// The other devices on the serial port of the device `i` get its baud rate and handshake,
    /// if its dialog changed its line (`old`: its settings before): the port has one of each, and
    /// a device with others is refused.
    fn share_line(&mut self, page: &mut Control, i: usize, old: &DeviceKind) {
        let line = |t: &TncSettings| (t.port.clone(), t.baudrate, t.rts_cts);
        let Some(new) = tnc_on_line(&self.entries[i].device.kind).map(line) else { return };
        if tnc_on_line(old).map(line).as_ref() == Some(&new) {
            return;
        }
        let (port, baudrate, rts_cts) = new;
        for n in (0..self.entries.len()).filter(|&n| n != i) {
            let e = &mut self.entries[n];
            if on_line(&e.device.kind, &port)
                .is_none_or(|t| (t.baudrate, t.rts_cts) == (baudrate, rts_cts))
            {
                continue;
            }
            if let DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Srp(t) =
                &mut e.device.kind
            {
                (t.baudrate, t.rts_cts) = (baudrate, rts_cts);
            }
            e.changed = true;
            self.refresh(page, n);
        }
    }

    /// The settings dialog closed: with OK the values of the dialog, checked and limited,
    /// become the device's new settings, and those of PaxNet name its channel as it is now.
    pub fn properties_closed(&mut self, page: &mut Control, i: usize, dialog: &Control, ok: bool) {
        self.taken_over = None;
        let Some(e) = self.entries.get_mut(i) else {
            return;
        };
        let class = DeviceClass::of(&e.device.kind);
        // (with the number a soundmodem gets here: its channel is stored by it)
        let old = channel_of(&e.device.kind);
        let before = e.device.kind.clone();
        if ok && let Some(d) = settings_of_mut(&mut e.device.kind) {
            d.read(dialog, class, &self.hardware);
            read_name(dialog, &mut e.device.kind);
            e.changed = true;
            self.number_soundmodem(i);
            self.share_line(page, i, &before);
        }
        if let (Some(old), Some(new)) = (old, channel_of(&self.entries[i].device.kind))
            && let Some(at) = self.entries.iter().position(Entry::is_node)
            && let DeviceKind::Node(n) = &self.entries[at].device.kind
        {
            let mut n = n.clone();
            if self.rename_ports(&mut n, [(old, new)].into_iter()) {
                self.entries[at].device.kind = DeviceKind::Node(n);
                self.entries[at].changed = true;
            }
        }
        // a hostmode device shows its parameters anew after the dialog
        if let Some(h) = self.entries[i].device.kind.hostmode() {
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
                if let Some(h) = self.entries[i].device.kind.hostmode() {
                    let h = h.clone();
                    self.entries[i].param_text = self.hostmode_param_text(&self.entries[i], &h);
                }
                self.refresh(page, i);
            }
        }
        self.update_calibrate(page);
    }

    /// Applies the page: the removed devices end, then each device takes its settings: one
    /// known not to be ready or whose connection changed starts again, one added starts; otherwise
    /// its links use the new layer 2 parameters and a hostmode TNC gets its new init commands.
    /// A disabled device ends and is not started (it keeps its port number, so that the
    /// numbers of the others stay); one enabled again starts. All ends come before the starts,
    /// so that a device that takes over the serial port of a disabled one finds it closed.
    /// Returns what the core is to do; `devices()` and `ports()` give the settings and ports in
    /// the new order.
    pub fn apply(&mut self, page: &mut Control) -> Vec<DeviceOp> {
        self.checks_changed(page);
        self.number_node();
        for e in self.entries.iter_mut().filter(|e| e.is_node()) {
            e.changed |= e.applied.as_ref() != Some(&e.device.kind);
        }
        let ops = self.apply_entries();
        for i in 0..self.entries.len() {
            self.entries[i].param_text = self.applied_text(&self.entries[i]);
            self.refresh(page, i);
        }
        self.update_buttons(page);
        ops
    }

    /// The devices of the page run; they become `devices` on these ports again. What the core is
    /// to do for it.
    pub fn take_back(&mut self, devices: Vec<(PortId, Device)>) -> Vec<DeviceOp> {
        let mut running = std::mem::take(&mut self.entries);
        for (port, device) in devices {
            let on_port = running.iter().position(|e| e.port == Some(port));
            let applied = on_port.map(|i| running.remove(i));
            self.entries.push(Entry {
                changed: applied.as_ref().is_some_and(|e| e.applied.as_ref() != Some(&device.kind)),
                started: applied.as_ref().is_some_and(|e| e.started),
                applied: applied.and_then(|e| e.applied),
                port: Some(port),
                lent: device.is_lent(),
                param_text: String::new(),
                device,
            });
        }
        self.deleted = running;
        self.apply_entries()
    }

    /// The core's part of [`DevicePage::apply`].
    fn apply_entries(&mut self) -> Vec<DeviceOp> {
        self.renamed = self.renamed_channels();
        let mut ends = Vec::new();
        let mut ops = Vec::new();
        for e in self.deleted.drain(..) {
            if let Some(port) = e.port.filter(|_| e.started) {
                ends.push(DeviceOp::Remove { port });
            }
        }
        for i in 0..self.entries.len() {
            self.apply_device(i, &mut ends, &mut ops);
        }
        self.order = self.ports_in_order();
        ends.append(&mut ops);
        let ops = ends;
        self.show_starting(&ops);
        ops
    }

    pub fn renamed(&self) -> &[(String, String)] {
        &self.renamed
    }

    /// The channels that have another name than when the page was applied before; one whose old
    /// name another device has now is none.
    fn renamed_channels(&self) -> Vec<(String, String)> {
        let id = |k: &DeviceKind| channel_of(k).map(|i| i.node_id());
        let now: Vec<String> = self.entries.iter().filter_map(|e| id(&e.device.kind)).collect();
        let renamed = self.entries.iter().filter_map(|e| {
            Some((id(e.applied.as_ref()?)?, id(&e.device.kind)?))
                .filter(|(old, _)| !now.contains(old))
        });
        renamed.collect()
    }

    /// Device `i` takes its settings ([`DevicePage::apply`]): what ends for it goes into `ends`,
    /// the rest into `ops`.
    fn apply_device(&mut self, i: usize, ends: &mut Vec<DeviceOp>, ops: &mut Vec<DeviceOp>) {
        let (tunes_radios, sets_access) = (self.tunes_radios, self.sets_access);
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
        e.lent = e.device.is_lent();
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
            return;
        }
        let old = e.applied.clone().unwrap_or_else(|| e.device.kind.clone());
        let new = &e.device.kind;
        // (one whose state is not known runs as far as this window can tell: its
        // connections must not end because of a setting elsewhere)
        let radio = new.radio().filter(|r| tunes_radios && old.radio().is_some_and(|o| o != *r));
        let mut tuned = old.clone();
        if let Some(r) = &radio {
            tuned.set_radio(r);
        }
        let access = new
            .channel_access()
            .filter(|a| sets_access && old.channel_access().is_some_and(|o| o != *a));
        if let Some(a) = &access {
            tuned.set_channel_access(a);
        }
        let restart = match status {
            Some(DeviceStatus::Ready) => e.changed && needs_restart(&tuned, new),
            Some(_) => true,
            None => e.changed,
        };
        if restart {
            ends.push(DeviceOp::Remove { port });
            ops.push(DeviceOp::Start { port, index: i });
        } else if e.changed {
            match (&old, new) {
                (DeviceKind::HostmodeSerial(a), DeviceKind::HostmodeSerial(b))
                | (
                    DeviceKind::Pactor(PactorSettings { modem: a, .. }),
                    DeviceKind::Pactor(PactorSettings { modem: b, .. }),
                ) => {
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
                    if let (Some(a), Some(seconds)) = (keepalive(&old), keepalive(new))
                        && a != seconds
                    {
                        ops.push(DeviceOp::SetKeepalive { port, seconds });
                    }
                    if let Some(radio) = radio {
                        ops.push(DeviceOp::SetRadio { port, radio });
                    }
                    if let Some(access) = access {
                        ops.push(DeviceOp::SetAccess { port, access });
                    }
                    if let (Some(a), Some(b)) = (ax25_text(&old), ax25_text(new))
                        && a != b
                        && let Some(params) = crate::specs::ax25_params(new)
                    {
                        ops.push(DeviceOp::SetParams { port, params });
                    }
                }
            }
        }
        e.applied = Some(e.device.kind.clone());
        e.changed = false;
    }

    /// A device that starts with `ops` is no longer inactive.
    fn show_starting(&mut self, ops: &[DeviceOp]) {
        for op in ops {
            if let DeviceOp::Start { port, .. } = op {
                let v = self.views.entry(*port).or_default();
                v.status = Some(DeviceStatus::Init);
                v.text = DeviceStatus::Init.text().to_string();
            }
        }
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
}

/// The settings dialog of a kind of device (the form of `DeviceClass::form`), but for the name,
/// which all have ([`show_name`]).
trait DeviceDialog {
    /// Puts the settings into the dialog.
    fn show(&self, form: &mut Control, shown: &Shown);
    /// Takes the values of the dialog of a device of `class`, checked and limited.
    fn read(&mut self, _dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {}
    /// What `hardware` has, into the open dialog of a device of `class`, if it lists
    /// them.
    fn update_ports(&self, _form: &mut Control, _class: DeviceClass, _hardware: &Hardware) {}
}

/// The settings of a TNC that can share its serial port with others: the ports of a KISS TNC, the
/// TNCs of a 6PACK ring and the ports of an SRP ring.
fn tnc_on_line(kind: &DeviceKind) -> Option<&TncSettings> {
    match kind {
        DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Srp(t) => Some(t),
        _ => None,
    }
}

/// Those of a device on the serial port `port`; none if that is empty.
fn on_line<'a>(kind: &'a DeviceKind, port: &str) -> Option<&'a TncSettings> {
    tnc_on_line(kind).filter(|t| !port.is_empty() && t.port.eq_ignore_ascii_case(port))
}

/// The highest KISS port, number of a TNC in a 6PACK ring or port of an SRP ring.
fn max_tnc_number(class: DeviceClass) -> i64 {
    if class == DeviceClass::Sixpack { MAX_SIXPACK_TNC } else { 15 }
}

/// The dialog of the device `kind`; none for the node, which has a window of its own.
fn dialog_of(kind: &DeviceKind) -> Option<&dyn DeviceDialog> {
    Some(match kind {
        DeviceKind::Axudp(a) => a,
        DeviceKind::AxudpUsers(a) => a,
        DeviceKind::Paxon(p) => p,
        DeviceKind::Axip(a) => a,
        DeviceKind::Ipkiss(i) => i,
        DeviceKind::Kiss(t)
        | DeviceKind::Sixpack(t)
        | DeviceKind::Srp(t)
        | DeviceKind::Aatis(t) => t,
        DeviceKind::Tnc7multi(t) => t,
        DeviceKind::Pr430(p) => p,
        DeviceKind::Direwolf(d) => d,
        DeviceKind::Agwpe(a) => a,
        DeviceKind::HostmodeSerial(h) => h,
        DeviceKind::Pactor(p) => p,
        DeviceKind::Soundmodem(s) => s,
        DeviceKind::Addon(v) => v,
        DeviceKind::Flexnet(f) => f,
        DeviceKind::Node(_) => return None,
    })
}

/// The dialog of the device `kind` to read its settings from; none for the node.
fn settings_of_mut(kind: &mut DeviceKind) -> Option<&mut dyn DeviceDialog> {
    match kind {
        DeviceKind::Axudp(a) => Some(a),
        DeviceKind::AxudpUsers(a) => Some(a),
        DeviceKind::Paxon(p) => Some(p),
        DeviceKind::Axip(a) => Some(a),
        DeviceKind::Ipkiss(i) => Some(i),
        DeviceKind::Kiss(t)
        | DeviceKind::Sixpack(t)
        | DeviceKind::Srp(t)
        | DeviceKind::Aatis(t) => Some(t),
        DeviceKind::Tnc7multi(t) => Some(t),
        DeviceKind::Pr430(p) => Some(p),
        DeviceKind::Direwolf(d) => Some(d),
        DeviceKind::Agwpe(a) => Some(a),
        DeviceKind::HostmodeSerial(h) => Some(h),
        DeviceKind::Pactor(p) => Some(p),
        DeviceKind::Soundmodem(s) => Some(s),
        DeviceKind::Addon(v) => Some(v),
        DeviceKind::Flexnet(f) => Some(f),
        DeviceKind::Node(_) => None,
    }
}

impl DeviceDialog for AxudpSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, axudp::STATUS, &shown.status);
        set_text(form, axudp::HOST, &self.host);
        set_text(form, axudp::REMOTE_PORT, &self.remote_port.to_string());
        set_text(form, axudp::LOCAL_PORT, &self.local_port.to_string());
        set_text(form, axudp::KEEPALIVE, &self.keepalive.to_string());
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.host = text(dialog, axudp::HOST).unwrap_or_default().trim().to_string();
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

impl DeviceDialog for AxudpUsersSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, users::STATUS, &shown.status);
        set_text(form, users::LOCAL_PORT, &self.local_port.to_string());
        set_checked(form, users::DIRECT, self.direct);
        set_checked(form, users::LOGIN, self.login);
        set_memo_lines(form, users::USERS, &self.users);
        // (a core that does not know it would take in everybody)
        let known = shown.hardware.user_login || self.login;
        for c in [users::LOGIN, users::USERS_LABEL, users::USERS] {
            set_enabled(form, c, known);
        }
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        let old = self.local_port as i64;
        self.local_port = read_number(dialog, users::LOCAL_PORT, old, 1, 65535) as u32;
        self.direct = checked(dialog, users::DIRECT).unwrap_or(self.direct);
        self.login = checked(dialog, users::LOGIN).unwrap_or(self.login);
        let lines = memo_lines(dialog, users::USERS);
        self.users = lines.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

impl DeviceDialog for PaxonSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, paxon_port::STATUS, &shown.status);
        set_text(form, paxon_port::ACCESS, &self.access);
        set_text(form, paxon_port::ADDRESS, &self.address);
        set_text(form, paxon_port::PORT, &self.port);
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.access = text(dialog, paxon_port::ACCESS).unwrap_or_default().trim().to_string();
        self.address = text(dialog, paxon_port::ADDRESS).unwrap_or_default().trim().to_string();
        self.port = combo_text(dialog, paxon_port::PORT).trim().to_string();
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

/// The access line in `dialog` of the port of another Paxon, with the address there.
pub fn access_entered(dialog: &Control) -> String {
    let entered = |name: &str| text(dialog, name).unwrap_or_default().trim().to_string();
    let (access, address) = (entered(paxon_port::ACCESS), entered(paxon_port::ADDRESS));
    let p = PaxonSettings { access, address, ..Default::default() };
    crate::specs::borrowed_access(&p).map_or(p.access, |a| a.to_line())
}

/// The ports that the Paxon of the access line in `dialog` lends, or why it does not tell (its
/// `error`): the first free one is taken if none is entered.
pub fn show_other_ports(dialog: &mut Control, ports: &[paxcore::LentPort], error: &str) {
    use i18n::form::paxon_device as t;
    let answer = if !error.is_empty() {
        error.to_string()
    } else if ports.is_empty() {
        i18n::tr!(t::NONE_LENT).to_string()
    } else {
        let shown = |p: &paxcore::LentPort| match p.by.as_str() {
            "" => p.id.clone(),
            by => i18n::tr!(t::LENT_TO, p.id.as_str(), by),
        };
        i18n::tr!(t::LENT_THERE, ports.iter().map(shown).collect::<Vec<_>>().join(", "))
    };
    set_caption(dialog, paxon_port::ANSWER, &answer);
    if error.is_empty() {
        let ids: Vec<&str> = ports.iter().map(|p| p.id.as_str()).collect();
        update_items(dialog, paxon_port::PORT, &ids);
        if combo_text(dialog, paxon_port::PORT).trim().is_empty()
            && let Some(free) = ports.iter().find(|p| p.by.is_empty())
        {
            set_text(dialog, paxon_port::PORT, &free.id);
        }
    }
}

impl DeviceDialog for AxipSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, axip::STATUS, &shown.status);
        set_text(form, axip::HOST, &self.host);
        set_text(form, axip::KEEPALIVE, &self.keepalive.to_string());
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.host = text(dialog, axip::HOST).unwrap_or_default().trim().to_string();
        let max = devices::axip::MAX_KEEPALIVE as i64;
        self.keepalive = read_number(dialog, axip::KEEPALIVE, self.keepalive as i64, 0, max) as u32;
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

/// How the frames get to a TNC with IPKISS, as its dialog lists it: without and with
/// [`IpkissSettings::axip`].
const IPKISS_TRANSPORTS: [&str; 2] = ["AXUDP", "AXIP"];

/// The transport chosen in the IPKISS dialog has changed: AXIP has no ports.
pub fn ipkiss_transport_changed(dialog: &mut Control) {
    let udp = selected(dialog, ipkiss::TRANSPORT) != Some(1);
    for name in [
        ipkiss::REMOTE_PORT_LABEL,
        ipkiss::REMOTE_PORT,
        ipkiss::LOCAL_PORT_LABEL,
        ipkiss::LOCAL_PORT,
    ] {
        set_enabled(dialog, name, udp);
    }
}

impl DeviceDialog for IpkissSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, ipkiss::STATUS, &shown.status);
        set_text(form, ipkiss::HOST, &self.host);
        set_items(form, ipkiss::TRANSPORT, &IPKISS_TRANSPORTS, Some(self.axip.into()));
        set_text(form, ipkiss::REMOTE_PORT, &self.remote_port.to_string());
        set_text(form, ipkiss::LOCAL_PORT, &self.local_port.to_string());
        ipkiss_transport_changed(form);
        set_text(form, ipkiss::TX_DELAY, &self.tx_delay.to_string());
        set_text(form, ipkiss::PERSIST, &self.persistence.to_string());
        set_text(form, ipkiss::SLOT_TIME, &self.slot_time.to_string());
        set_text(form, ipkiss::TX_TAIL, &self.tx_tail.to_string());
        set_checked(form, ipkiss::FULL_DUPLEX, self.full_duplex);
        set_checked(form, ipkiss::CRC, self.crc);
        show_ax25(form, &self.parameters);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.host = text(dialog, ipkiss::HOST).unwrap_or_default().trim().to_string();
        self.axip = selected(dialog, ipkiss::TRANSPORT).map_or(self.axip, |i| i == 1);
        let port = |name: &str, old: u32| read_number(dialog, name, old as i64, 1, 65535) as u32;
        self.remote_port = port(ipkiss::REMOTE_PORT, self.remote_port);
        self.local_port = port(ipkiss::LOCAL_PORT, self.local_port);
        let byte = |name: &str, old: u32| read_number(dialog, name, old as i64, 0, 255) as u32;
        self.tx_delay = byte(ipkiss::TX_DELAY, self.tx_delay);
        self.persistence = byte(ipkiss::PERSIST, self.persistence);
        self.slot_time = byte(ipkiss::SLOT_TIME, self.slot_time);
        self.tx_tail = byte(ipkiss::TX_TAIL, self.tx_tail);
        self.full_duplex = checked(dialog, ipkiss::FULL_DUPLEX).unwrap_or(self.full_duplex);
        self.crc = checked(dialog, ipkiss::CRC).unwrap_or(self.crc);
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
const KISS_TEMPLATES: [&str; 5] = [
    "TNC2 (TAPR)",
    "TNC2 (TheFirmware)",
    "Kenwood TH-D72, TM-D710",
    "Kenwood TH-D74, TH-D75",
    "Kenwood TS-2000",
];

/// The TNCs whose lines for the way to SRP the dialog knows. After "@K" the modems of SCS are in
/// KISS and find SRP themselves (their manual); a TNC with TRKISS needs no lines.
const SRP_TEMPLATES: [&str; 1] = ["SCS PTC-IIpro, DR-7800"];

/// The rates on the air the templates of the radios offer.
const KISS_AIR_RATES: [&str; 2] = ["1200", "9600"];

/// Whether the template sets the data band: a radio with a TNC, but for the TS-2000, which has
/// it in its menu.
fn template_has_band(template: usize) -> bool {
    matches!(template, 2 | 3)
}

/// Whether the template sets the rate on the air (a radio with a TNC).
fn template_has_rate(template: usize) -> bool {
    template >= 2
}

/// The lines that switch the TNC of the template into KISS, on data band `band` (0: A, 1: B)
/// and with 9600 bit/s on the air if `fast`; from the manuals of the makers. An empty line is
/// a pause.
fn kiss_template(template: usize, band: usize, fast: bool) -> Vec<String> {
    let rate = format!("HB {}", if fast { 9600 } else { 1200 });
    let lines: Vec<String> = match template {
        0 => vec!["KISS ON".into(), "RESTART".into()],
        1 => vec!["^$1B@K".into()],
        // into the packet mode of the radio, whose TNC then starts
        2 => vec![
            format!("TN 2,{band}"),
            String::new(),
            String::new(),
            rate,
            "KISS ON".into(),
            "RESTART".into(),
        ],
        // its TNC is switched on in the menu of the radio; XON and XOFF are data in KISS
        4 => vec!["XFLOW OFF".into(), rate, "KISS ON".into(), "RESTART".into()],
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
    let template = selected(dialog, tnc::TEMPLATE);
    let (band, rate) =
        (template.is_some_and(template_has_band), template.is_some_and(template_has_rate));
    for (name, on) in [
        (tnc::DATA_BAND_LABEL, band),
        (tnc::DATA_BAND, band),
        (tnc::AIR_RATE_LABEL, rate),
        (tnc::AIR_RATE, rate),
    ] {
        set_enabled(dialog, name, on);
    }
}

/// The checksum chosen in the TNC dialog has changed: with one the TNC does not tell when a
/// frame has gone out.
pub fn kiss_checksum_changed(dialog: &mut Control) {
    let none = selected(dialog, tnc::CHECKSUM).is_none_or(|i| i == 0);
    set_enabled(dialog, tnc::ACK, none);
}

/// The lines of the template chosen in the TNC dialog go into it.
pub fn fill_in_kiss_template(dialog: &mut Control) {
    let Some(template) = selected(dialog, tnc::TEMPLATE) else { return };
    let lines = if items(dialog, tnc::TEMPLATE) == SRP_TEMPLATES {
        vec!["@K".into()]
    } else {
        let band = selected(dialog, tnc::DATA_BAND).unwrap_or(0);
        let fast = selected(dialog, tnc::AIR_RATE) == Some(1);
        kiss_template(template, band, fast)
    };
    set_memo_lines(dialog, tnc::KISS_INIT, &lines);
    set_checked(dialog, tnc::KISS_LEAVE, true);
    set_memo_lines(dialog, tnc::KISS_EXIT, &[]);
}

/// The page of the lines into KISS and out of it is for a KISS or SRP TNC on a serial port only.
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
        let srp = shown.class == DeviceClass::Srp;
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
        // TX tail is for KISS and SRP, sending the parameters or not and the checksum are KISS
        // only; the KISS port is the number of the TNC in the ring for 6PACK, the port of the
        // ring for SRP
        for c in [tnc::TX_TAIL_LABEL, tnc::TX_TAIL] {
            set_visible(form, c, kiss || srp);
        }
        for c in [tnc::SEND_PARAMS, tnc::CHECKSUM_LABEL, tnc::CHECKSUM, tnc::ACK] {
            set_visible(form, c, kiss);
        }
        let checksum = KissChecksum::ALL.iter().position(|&c| c == self.kiss_checksum);
        set_items(form, tnc::CHECKSUM, &checksum_names(), checksum);
        set_checked(form, tnc::ACK, self.kiss_ack);
        kiss_checksum_changed(form);
        if kiss || srp {
            if srp {
                crate::forms::tnc_device::without_radio(form);
                set_items(form, tnc::TEMPLATE, &SRP_TEMPLATES, Some(0));
            } else {
                set_items(form, tnc::TEMPLATE, &KISS_TEMPLATES, Some(0));
                set_items(form, tnc::DATA_BAND, &["A", "B"], Some(0));
                set_items(form, tnc::AIR_RATE, &KISS_AIR_RATES, Some(0));
                kiss_template_changed(form);
            }
            set_memo_lines(form, tnc::KISS_INIT, &self.kiss_init);
            set_checked(form, tnc::KISS_LEAVE, self.kiss_leave);
            set_memo_lines(form, tnc::KISS_EXIT, &self.kiss_exit);
        } else {
            hide_kiss_page(form);
        }
        for c in [tnc::KISS_PORT_LABEL, tnc::KISS_PORT] {
            set_visible(form, c, kiss || sixpack || srp);
        }
        if sixpack || srp {
            use i18n::form::tnc_device as t;
            let label = if srp { t::RING_PORT_LABEL } else { t::TNC_NUMBER_LABEL };
            set_caption(form, tnc::KISS_PORT_LABEL, i18n::tr!(label));
        }
        // below the last field of the kind
        crate::forms::tnc_device::place_name(form, if kiss { 259 } else { 201 });
        // the modem has no handshake lines
        set_visible(form, tnc::RTS_CTS, !aatis);
        show_ax25(form, &self.parameters);
    }

    fn update_ports(&self, form: &mut Control, class: DeviceClass, hardware: &Hardware) {
        // (an AATiS modem is on the USB)
        let aatis = class == DeviceClass::Aatis;
        let ports = if aatis { &hardware.modems } else { &hardware.serial_ports };
        update_items(form, tnc::PORT, ports);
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
        let max = max_tnc_number(class);
        self.kiss_port = read_number(dialog, tnc::KISS_PORT, self.kiss_port as i64, 0, max) as u32;
        let checksum = selected(dialog, tnc::CHECKSUM).and_then(|i| KissChecksum::ALL.get(i));
        // (the high ports have none)
        self.kiss_checksum =
            checksum.copied().unwrap_or(self.kiss_checksum).for_port(self.kiss_port);
        self.kiss_ack = checked(dialog, tnc::ACK).unwrap_or(self.kiss_ack)
            && class == DeviceClass::Kiss
            && self.kiss_checksum.is_none();
        if matches!(class, DeviceClass::Kiss | DeviceClass::Srp) {
            self.kiss_init = memo_lines(dialog, tnc::KISS_INIT);
            self.kiss_leave = checked(dialog, tnc::KISS_LEAVE).unwrap_or(self.kiss_leave);
            self.kiss_exit = memo_lines(dialog, tnc::KISS_EXIT);
        }
        self.send_params = checked(dialog, tnc::SEND_PARAMS).unwrap_or(self.send_params);
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

impl DeviceDialog for Tnc7multiSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        set_caption(form, tnc7::STATUS, &shown.status);
        set_items(form, tnc7::PORT, &shown.hardware.serial_ports, None);
        set_text(form, tnc7::PORT, &self.port);
        let bauds: Vec<String> = TNC7MULTI_BAUDRATES.iter().map(u32::to_string).collect();
        set_items(form, tnc7::BAUD_RATE, &bauds, None);
        set_text(form, tnc7::BAUD_RATE, &self.baudrate.to_string());
        let rates: Vec<String> = config::TNC7MULTI_RATES.iter().map(u32::to_string).collect();
        let rate = config::TNC7MULTI_RATES.iter().position(|&r| r == self.rate);
        set_items(form, tnc7::RATE, &rates, rate);
        for (name, value) in [
            (tnc7::MODULATION, self.modulation),
            (tnc7::TX_FILTER, self.tx_filter),
            (tnc7::MUTE, self.mute),
            (tnc7::TX_DELAY, self.tx_delay),
            (tnc7::PERSIST, self.persistence),
            (tnc7::SLOT_TIME, self.slot_time),
        ] {
            set_text(form, name, &value.to_string());
        }
        set_checked(form, tnc7::FULL_DUPLEX, self.full_duplex);
        show_ax25(form, &self.parameters);
    }

    fn update_ports(&self, form: &mut Control, _class: DeviceClass, hardware: &Hardware) {
        update_items(form, tnc7::PORT, &hardware.serial_ports);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        self.port = devices::tnc::normalize_port_name(&combo_text(dialog, tnc7::PORT));
        let baudrate = combo_text(dialog, tnc7::BAUD_RATE);
        self.baudrate = parse_clamped(&baudrate, self.baudrate as i64, 50, 4_000_000) as u32;
        let rate = selected(dialog, tnc7::RATE).and_then(|i| config::TNC7MULTI_RATES.get(i));
        self.rate = rate.copied().unwrap_or(self.rate);
        for (name, value, min, max) in [
            (tnc7::MODULATION, &mut self.modulation, 100, config::TNC7MULTI_MAX_MODULATION),
            (tnc7::TX_FILTER, &mut self.tx_filter, 0, 15),
            (tnc7::MUTE, &mut self.mute, 0, 255),
            (tnc7::TX_DELAY, &mut self.tx_delay, 0, config::TNC7MULTI_MAX_TX_DELAY),
            (tnc7::PERSIST, &mut self.persistence, 0, 255),
            (tnc7::SLOT_TIME, &mut self.slot_time, 0, 255),
        ] {
            *value = read_number(dialog, name, (*value).into(), min, max.into()) as u32;
        }
        self.full_duplex = checked(dialog, tnc7::FULL_DUPLEX).unwrap_or(self.full_duplex);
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

    fn update_ports(&self, form: &mut Control, _class: DeviceClass, hardware: &Hardware) {
        update_items(form, pr430_form::PORT, &hardware.serial_ports);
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
        for name in [tnc::RTS_CTS, tnc::CHECKSUM_LABEL, tnc::CHECKSUM, tnc::ACK] {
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
fn show_ptt_method(form: &mut Control, method: config::PttMethod, civ: bool, hardware: &Hardware) {
    let cm108 = !civ && method == config::PttMethod::Cm108;
    let some = civ || method != config::PttMethod::None;
    let ports = if cm108 {
        hardware.cm108.clone()
    } else if some {
        hardware.serial_ports.clone()
    } else {
        Vec::new()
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
    // (the extensions have none)
    if let Some(hint) = form.find_mut(soundmodem::HINT) {
        hint.visible = !civ;
    }
    let port = combo_text(form, soundmodem::PTT_PORT);
    set_items(form, soundmodem::PTT_PORT, &ports, None);
    set_text(form, soundmodem::PTT_PORT, &port);
    for c in [soundmodem::PTT_PORT_LABEL, soundmodem::PTT_PORT] {
        set_enabled(form, c, some);
    }
    for c in [soundmodem::GPIO_LABEL, soundmodem::GPIO] {
        set_enabled(form, c, cm108);
    }
}

fn soundmodem_ptt_changed(dialog: &mut Control, hardware: &Hardware) {
    if let Some(m) = ptt_method(dialog) {
        show_ptt_method(dialog, m, civ_chosen(dialog), hardware);
    }
}

/// The balance of the tones is for 1200 baud alone; Robust Packet has an error correction of its
/// own.
pub fn soundmodem_mode_changed(dialog: &mut Control) {
    let mode = selected(dialog, soundmodem::MODE).and_then(|i| devices::soundmodem::MODES.get(i));
    for c in [soundmodem::EMPHASIS_LABEL, soundmodem::EMPHASIS] {
        set_enabled(dialog, c, mode == Some(&1200));
    }
    for c in [soundmodem::FEC_LABEL, soundmodem::FEC] {
        set_enabled(dialog, c, !mode.is_some_and(|&m| config::is_robust(m)));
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

/// The sound devices `found` now in a list of [`show_sound_devices`] the user may be working
/// with: the one `stored` and the one chosen stay in it, also while they are unplugged.
fn update_sound_devices(form: &mut Control, name: &str, found: &[String], stored: &str) {
    use i18n::form::soundmodem_device as t;
    let chosen = read_sound_device(form, name, stored);
    let mut list = vec![i18n::tr!(t::DEFAULT_DEVICE).to_string()];
    list.extend_from_slice(found);
    for kept in [stored, &chosen] {
        if !kept.is_empty() && !list[1..].iter().any(|d| d == kept) {
            list.push(kept.to_string());
        }
    }
    update_items(form, name, &list);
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

/// The sound card and the PTT in the dialogs of the soundmodem and of the extensions.
fn show_card(s: &SoundmodemSettings, form: &mut Control, shown: &Shown) {
    show_sound_channels(form, s, shown.hardware.sound_channels);
    set_caption(form, soundmodem::STATUS, &shown.status);
    let (inputs, outputs) = (&shown.hardware.sound_inputs, &shown.hardware.sound_outputs);
    show_sound_devices(form, soundmodem::INPUT, inputs.clone(), &s.input);
    show_sound_devices(form, soundmodem::OUTPUT, outputs.clone(), &s.output);
    set_text(form, soundmodem::LEVEL, &s.level.to_string());
    let civ = s.civ.is_some();
    let index = PTT_METHODS.iter().position(|&m| m == s.ptt);
    set_items(
        form,
        soundmodem::PTT,
        &ptt_names(civ || shown.hardware.civ_ptt),
        if civ { Some(PTT_METHODS.len()) } else { index },
    );
    set_text(form, soundmodem::PTT_PORT, &s.ptt_port);
    show_ptt_method(form, s.ptt, civ, shown.hardware);
    let c = s.civ.clone().unwrap_or_default();
    set_text(form, soundmodem::CIV_ADDRESS, &format!("{:02X}", c.address));
    set_text(form, soundmodem::CIV_OWN, &format!("{:02X}", c.own));
    let mut rates = CIV_BAUD_RATES.to_vec();
    if !rates.contains(&c.baudrate) {
        rates.push(c.baudrate);
    }
    let names: Vec<String> = rates.iter().map(u32::to_string).collect();
    let index = rates.iter().position(|&b| b == c.baudrate);
    set_items(form, soundmodem::CIV_BAUD, &names, index);
    set_text(form, soundmodem::GPIO, &s.gpio.to_string());
    show_signal(form, shown.view.and_then(|v| v.signal.as_ref()));
}

/// What [`show_card`] shows, read back.
fn read_card(s: &mut SoundmodemSettings, dialog: &Control) {
    s.input = read_sound_device(dialog, soundmodem::INPUT, &s.input);
    s.output = read_sound_device(dialog, soundmodem::OUTPUT, &s.output);
    let sides = [config::SoundChannel::Left, config::SoundChannel::Right];
    if let Some(i) = selected(dialog, soundmodem::INPUT_CHANNEL) {
        s.input_channel = sides.get(i).copied().unwrap_or_default();
    }
    if let Some(i) = selected(dialog, soundmodem::OUTPUT_CHANNEL) {
        s.output_channel = i.checked_sub(1).and_then(|i| sides.get(i).copied());
    }
    s.level = read_number(dialog, soundmodem::LEVEL, s.level as i64, 1, 100) as u32;
    s.ptt = ptt_method(dialog).unwrap_or(s.ptt);
    s.ptt_port = combo_text(dialog, soundmodem::PTT_PORT).trim().to_string();
    s.civ = civ_chosen(dialog).then(|| {
        let old = s.civ.clone().unwrap_or_default();
        let rate = selected(dialog, soundmodem::CIV_BAUD)
            .and_then(|i| items(dialog, soundmodem::CIV_BAUD).get(i)?.parse().ok());
        config::CivSettings {
            address: read_civ_address(dialog, soundmodem::CIV_ADDRESS, old.address),
            own: read_civ_address(dialog, soundmodem::CIV_OWN, old.own),
            baudrate: rate.unwrap_or(old.baudrate),
        }
    });
    if s.civ.is_some() || matches!(s.ptt, config::PttMethod::Rts | config::PttMethod::Dtr) {
        s.ptt_port = devices::tnc::normalize_port_name(&s.ptt_port);
    }
    s.gpio = read_number(dialog, soundmodem::GPIO, s.gpio as i64, 1, 8) as u32;
}

impl DeviceDialog for SoundmodemSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        show_card(self, form, shown);
        // (Robust Packet, last in the list, for a core that has it, or if it is set)
        let robust = shown.hardware.robust_packet || config::is_robust(self.baudrate);
        let modes = devices::soundmodem::MODES.iter().filter(|&&b| robust || !config::is_robust(b));
        let modes: Vec<&str> = modes.map(|&b| devices::soundmodem::mode_name(b)).collect();
        let mode = devices::soundmodem::MODES.iter().position(|&b| b == self.baudrate);
        set_items(form, soundmodem::MODE, &modes, mode.or(Some(0)));
        // (a core that does not know it does not get it, unless it is set)
        set_text(form, soundmodem::EMPHASIS, &self.emphasis.to_string());
        for c in [soundmodem::EMPHASIS_LABEL, soundmodem::EMPHASIS] {
            let known = shown.hardware.sound_emphasis;
            crate::controls::set_visible(form, c, known || self.emphasis != 0);
        }
        soundmodem_mode_changed(form);
        let fec = FEC_METHODS.iter().position(|&f| f == self.fec);
        set_items(form, soundmodem::FEC, &fec_names(), fec.or(Some(0)));
        set_text(form, soundmodem::TX_DELAY, &self.tx_delay.to_string());
        set_text(form, soundmodem::PERSIST, &self.persistence.to_string());
        set_text(form, soundmodem::SLOT_TIME, &self.slot_time.to_string());
        set_text(form, soundmodem::TX_TAIL, &self.tx_tail.to_string());
        set_checked(form, soundmodem::FULL_DUPLEX, self.full_duplex);
        show_ax25(form, &self.parameters);
    }

    fn update_ports(&self, form: &mut Control, _class: DeviceClass, hardware: &Hardware) {
        update_sound_devices(form, soundmodem::INPUT, &hardware.sound_inputs, &self.input);
        update_sound_devices(form, soundmodem::OUTPUT, &hardware.sound_outputs, &self.output);
        let serial =
            matches!(ptt_method(form), Some(config::PttMethod::Rts | config::PttMethod::Dtr));
        if serial || civ_chosen(form) {
            update_items(form, soundmodem::PTT_PORT, &hardware.serial_ports);
        } else if ptt_method(form) == Some(config::PttMethod::Cm108) {
            update_items(form, soundmodem::PTT_PORT, &hardware.cm108);
        }
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, _hardware: &Hardware) {
        read_card(self, dialog);
        let mode =
            selected(dialog, soundmodem::MODE).and_then(|i| devices::soundmodem::MODES.get(i));
        self.baudrate = mode.copied().unwrap_or(self.baudrate);
        let fec = selected(dialog, soundmodem::FEC).and_then(|i| FEC_METHODS.get(i));
        self.fec = fec.copied().unwrap_or(self.fec);
        let most = i64::from(config::SOUNDMODEM_MAX_EMPHASIS);
        let old = i64::from(self.emphasis);
        self.emphasis = read_number(dialog, soundmodem::EMPHASIS, old, -most, most) as i32;
        let byte = |name: &str, old: u32| read_number(dialog, name, old as i64, 0, 255) as u32;
        self.tx_delay = byte(soundmodem::TX_DELAY, self.tx_delay);
        self.persistence = byte(soundmodem::PERSIST, self.persistence);
        self.slot_time = byte(soundmodem::SLOT_TIME, self.slot_time);
        self.tx_tail = byte(soundmodem::TX_TAIL, self.tx_tail);
        self.full_duplex = checked(dialog, soundmodem::FULL_DUPLEX).unwrap_or(self.full_duplex);
        self.parameters = read_ax25(dialog, &self.parameters);
    }
}

/// What an extension has in common with the soundmodem.
fn addon_sound(v: &AddonSettings) -> SoundmodemSettings {
    SoundmodemSettings {
        input: v.input.clone(),
        output: v.output.clone(),
        input_channel: v.input_channel,
        output_channel: v.output_channel,
        level: v.level,
        ptt: v.ptt,
        ptt_port: v.ptt_port.clone(),
        gpio: v.gpio,
        civ: v.civ.clone(),
        ..SoundmodemSettings::default()
    }
}

/// The extension `id` in the dialog: what it is, or why it cannot be used, and its settings with
/// the values `stored`.
fn show_addon(
    form: &mut Control,
    hardware: &Hardware,
    id: &str,
    stored: &BTreeMap<String, String>,
) {
    let code = i18n::language().code();
    let description = extension(hardware, id).and_then(|e| e.description.as_ref());
    set_caption(form, addon::TEXT, &extension_about(hardware, id));
    let values = description.map(|d| d.values(stored)).unwrap_or_default();
    let settings = description.map_or(&[][..], |d| &d.settings);
    for (i, c) in addon::SETTINGS.iter().enumerate() {
        let s = settings.get(i);
        let value = s.and_then(|s| values.get(&s.key)).map(String::as_str).unwrap_or_default();
        let label = s.map(|s| s.label.in_language(code)).unwrap_or_default();
        set_caption(form, c.label, &format!("{label}:"));
        set_caption(form, c.switch, label);
        let kind = s.map(|s| &s.value);
        if let Some(Value::Choice { choices }) = kind {
            let names: Vec<&str> = choices.iter().map(|c| c.label.in_language(code)).collect();
            let i = choices.iter().position(|c| c.value == value);
            set_items(form, c.choice, &names, i);
        }
        let edit = matches!(kind, Some(Value::Number { .. } | Value::Text { .. }));
        let choice = matches!(kind, Some(Value::Choice { .. }));
        set_text(form, c.edit, if edit { value } else { "" });
        set_checked(form, c.switch, value == "yes");
        crate::controls::set_visible(form, c.label, edit || choice);
        crate::controls::set_visible(form, c.choice, choice);
        crate::controls::set_visible(form, c.edit, edit);
        crate::controls::set_visible(form, c.switch, matches!(kind, Some(Value::Switch)));
    }
    show_addon_hints(form, description, &values);
}

/// The hints of what is chosen.
fn show_addon_hints(
    form: &mut Control,
    description: Option<&Description>,
    values: &BTreeMap<String, String>,
) {
    let code = i18n::language().code();
    let hints = description.map(|d| d.hints(values)).unwrap_or_default();
    let hints: Vec<&str> = hints.iter().map(|h| h.in_language(code)).collect();
    set_caption(form, addon::ADDON_HINT, &hints.join("\n"));
}

/// The values in the dialog; what is not possible is the default.
fn read_addon(dialog: &Control, d: &Description) -> BTreeMap<String, String> {
    let value = |(s, c): (&Setting, &addon::Setting)| {
        let value = match &s.value {
            Value::Choice { choices } => {
                selected(dialog, c.choice).and_then(|i| choices.get(i)).map(|c| c.value.clone())
            }
            Value::Number { min, max } => {
                let old = s.default.parse().unwrap_or(*min);
                Some(read_number(dialog, c.edit, old, *min, *max).to_string())
            }
            Value::Switch => {
                checked(dialog, c.switch).map(|on| if on { "yes" } else { "no" }.into())
            }
            Value::Text { .. } => text(dialog, c.edit),
            Value::Other => None,
        };
        (s.key.clone(), value.unwrap_or_default())
    };
    d.values(&d.settings.iter().zip(&addon::SETTINGS).map(value).collect())
}

/// The dialog of an extension: that of the soundmodem with settings of its own.
impl DeviceDialog for AddonSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        show_card(&addon_sound(self), form, shown);
        show_addon(form, shown.hardware, &self.extension, &self.values);
    }

    fn update_ports(&self, form: &mut Control, class: DeviceClass, hardware: &Hardware) {
        addon_sound(self).update_ports(form, class, hardware);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, hardware: &Hardware) {
        let mut s = addon_sound(self);
        read_card(&mut s, dialog);
        let found = extension(hardware, &self.extension);
        // (what cannot be shown stays)
        if let Some(d) = found.and_then(|e| e.description.as_ref()) {
            self.values = read_addon(dialog, d);
            self.values.retain(|k, v| d.settings.iter().any(|s| s.key == *k && s.default != *v));
        }
        self.input = s.input;
        self.output = s.output;
        self.input_channel = s.input_channel;
        self.output_channel = s.output_channel;
        self.level = s.level;
        self.ptt = s.ptt;
        self.ptt_port = s.ptt_port;
        self.gpio = s.gpio;
        self.civ = s.civ;
    }
}

impl DeviceDialog for HostmodeSerialSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        // Windows numbers COM ports up to COM255
        let (ports, port) = hostmode_ports(self, shown.hardware);
        set_items(form, hostmode::PORT, &ports, port);
        set_text(
            form,
            hostmode::PORT,
            &port.map_or_else(|| self.port.clone(), |i| ports[i].clone()),
        );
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

    fn update_ports(&self, form: &mut Control, _class: DeviceClass, hardware: &Hardware) {
        update_items(form, hostmode::PORT, &hostmode_ports(self, hardware).0);
    }

    fn read(&mut self, dialog: &Control, _class: DeviceClass, hardware: &Hardware) {
        set_hostmode_port(self, &combo_text(dialog, hostmode::PORT), hardware);
        // nothing selected: the value stays
        let bauds = items(dialog, hostmode::BAUD_RATE);
        if let Some(b) = selected(dialog, hostmode::BAUD_RATE).and_then(|i| bauds.get(i)) {
            self.baudrate = b.parse().unwrap_or(38400);
        }
        self.init = memo_lines(dialog, hostmode::INIT);
        self.deinit = memo_lines(dialog, hostmode::DEINIT);
    }
}

/// The connection and the commands are those of a hostmode TNC, in controls of the same names.
impl DeviceDialog for PactorSettings {
    fn show(&self, form: &mut Control, shown: &Shown) {
        use i18n::form::pactor_device as t;
        self.modem.show(form, shown);
        // the radio channels have the type of the modem in their names
        let ready = shown.view.filter(|_| shown.state == Some(DeviceStatus::Ready));
        let channels = ready.into_iter().flat_map(|v| &v.radio).map(|(_, name)| name.as_str());
        let status: Vec<&str> = [shown.status.as_str()].into_iter().chain(channels).collect();
        set_caption(form, pactor::STATUS, &status.join(", "));
        let rates: Vec<String> = [t::UNCHANGED.text()]
            .into_iter()
            .chain(config::PACTOR_PACKET_RATES)
            .map(String::from)
            .collect();
        let rate = config::PACTOR_PACKET_RATES.iter().position(|r| *r == self.packet_rate);
        set_items(form, pactor::PACKET_RATE, &rates, Some(rate.map_or(0, |i| i + 1)));
        set_text(form, pactor::TX_DELAY, &self.tx_delay.to_string());
        set_checked(form, pactor::LISTEN, self.listen);
    }

    fn update_ports(&self, form: &mut Control, class: DeviceClass, hardware: &Hardware) {
        self.modem.update_ports(form, class, hardware);
    }

    fn read(&mut self, dialog: &Control, class: DeviceClass, hardware: &Hardware) {
        self.modem.read(dialog, class, hardware);
        if let Some(i) = selected(dialog, pactor::PACKET_RATE) {
            let rate = i.checked_sub(1).and_then(|i| config::PACTOR_PACKET_RATES.get(i));
            self.packet_rate = rate.copied().unwrap_or_default().to_string();
        }
        let max = config::PACTOR_MAX_TX_DELAY.into();
        self.tx_delay = read_number(dialog, pactor::TX_DELAY, self.tx_delay.into(), 0, max) as u32;
        self.listen = checked(dialog, pactor::LISTEN).unwrap_or(self.listen);
    }
}

/// The FlexNet kernel: its version and radio ports, nothing to set but the name.
impl DeviceDialog for FlexnetSettings {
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
        DeviceKind::AxudpUsers(a) => Some(&a.parameters),
        DeviceKind::Axip(a) => Some(&a.parameters),
        DeviceKind::Ipkiss(i) => Some(&i.parameters),
        DeviceKind::Kiss(t)
        | DeviceKind::Sixpack(t)
        | DeviceKind::Srp(t)
        | DeviceKind::Aatis(t) => Some(&t.parameters),
        DeviceKind::Tnc7multi(t) => Some(&t.parameters),
        DeviceKind::Pr430(p) => Some(&p.parameters),
        DeviceKind::Direwolf(d) => Some(&d.parameters),
        DeviceKind::Agwpe(a) => Some(&a.parameters),
        DeviceKind::Soundmodem(s) => Some(&s.parameters),
        DeviceKind::Paxon(p) => Some(&p.parameters),
        // layer 2 in the device; the node is none
        DeviceKind::HostmodeSerial(_)
        | DeviceKind::Pactor(_)
        | DeviceKind::Flexnet(_)
        | DeviceKind::Addon(_)
        | DeviceKind::Node(_) => None,
    }
}

fn hostmode_reopens(a: &HostmodeSerialSettings, b: &HostmodeSerialSettings) -> bool {
    let network = devices::tnc::network_address(&a.port).is_some();
    a.port != b.port || (a.baudrate != b.baudrate && !network)
}

/// Whether the device has to be opened again for the new settings (otherwise only the layer 2
/// parameters or the init commands change): `AxudpParams::needs_restart`,
/// `AxipParams::needs_restart`, `IpkissParams::needs_restart`, `TncParams::needs_restart`, a
/// hostmode TNC on another port or with another baud rate (one in the network has none).
pub fn needs_restart(old: &DeviceKind, new: &DeviceKind) -> bool {
    use crate::specs::{DeviceSpec, device_spec};
    match (old, new) {
        (DeviceKind::HostmodeSerial(a), DeviceKind::HostmodeSerial(b)) => hostmode_reopens(a, b),
        // (the modem takes its other settings when it is opened)
        (DeviceKind::Pactor(a), DeviceKind::Pactor(b)) => {
            let own = |p: &PactorSettings| (p.packet_rate.clone(), p.tx_delay, p.listen);
            hostmode_reopens(&a.modem, &b.modem) || own(a) != own(b)
        }
        (DeviceKind::Flexnet(_), DeviceKind::Flexnet(_)) => false,
        (DeviceKind::Node(_), DeviceKind::Node(_)) => false,
        // all but the name
        (DeviceKind::Addon(a), DeviceKind::Addon(b)) => {
            AddonSettings { name: String::new(), ..a.clone() }
                != AddonSettings { name: String::new(), ..b.clone() }
        }
        (DeviceKind::Paxon(a), DeviceKind::Paxon(b)) => {
            (&a.access, &a.address, &a.port) != (&b.access, &b.address, &b.port)
        }
        _ => match (device_spec(old), device_spec(new)) {
            (Some(DeviceSpec::Axudp(a)), Some(DeviceSpec::Axudp(b))) => a.needs_restart(&b),
            (Some(DeviceSpec::AxudpUsers(a)), Some(DeviceSpec::AxudpUsers(b))) => {
                a.needs_restart(&b)
            }
            (Some(DeviceSpec::Axip(a)), Some(DeviceSpec::Axip(b))) => a.needs_restart(&b),
            (Some(DeviceSpec::Ipkiss(a)), Some(DeviceSpec::Ipkiss(b))) => a.needs_restart(&b),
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
    let t3 = (p.t3 / 1000) as i64;
    let shown = n(ax25_page::T3, t3, 0, MAX_T3);
    if shown != t3 {
        p.t3 = shown as u32 * 1000;
    }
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
        assert_eq!(crate::specs::hostmode_port(&h), "/dev/ttyUSB0");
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

    /// A modem in the network: its address as typed, without a baud rate in the list.
    #[test]
    fn hostmode_port_in_the_network() {
        for core in [core_on("linux", &["/dev/ttyUSB0"]), core_on("windows", &["COM3"])] {
            let mut h = HostmodeSerialSettings::default();
            set_hostmode_port(&mut h, " pxdragon-lan:3000 ", &core);
            assert_eq!(h.port, "pxdragon-lan:3000");
            assert_eq!(hostmode_text(&h), "pxdragon-lan:3000");
            let (ports, index) = hostmode_ports(&h, &core);
            assert_eq!(ports, ["pxdragon-lan:3000", &core.serial_ports[0]]);
            assert_eq!(index, Some(0));
            let other = HostmodeSerialSettings { baudrate: 9600, ..h.clone() };
            let kind = DeviceKind::HostmodeSerial;
            assert!(!needs_restart(&kind(h.clone()), &kind(other)));
            let serial = HostmodeSerialSettings { port: "COM4".into(), ..h.clone() };
            assert!(needs_restart(&kind(h), &kind(serial)));
        }
    }

    /// The dialog of a PACTOR modem shows the settings and gives them back; only the init commands
    /// reach a modem that runs without opening it again.
    #[test]
    fn the_pactor_dialog_shows_and_keeps_the_settings() {
        let fonts = crate::resources::fonts();
        let mut form = crate::forms::by_name(pactor::FORM).unwrap()(i18n::Language::German, &fonts);
        let core = core_on("linux", &["/dev/ttyUSB0"]);
        let modem = HostmodeSerialSettings {
            port: "pxdragon-lan:3000".into(),
            init: vec!["O 4".into()],
            ..Default::default()
        };
        let p = PactorSettings { modem, packet_rate: "R600".into(), tx_delay: 250, listen: false };
        let radio = [
            (paxcore::RadioId::Only, "DR-9400 Packet"),
            (paxcore::RadioId::PACTOR, "DR-9400 PACTOR"),
        ];
        let view = PortView {
            radio: radio.map(|(id, name)| (id, name.to_string())).to_vec(),
            ..Default::default()
        };
        let shown = Shown {
            class: DeviceClass::Pactor,
            status: "Bereit".into(),
            state: Some(DeviceStatus::Ready),
            view: Some(&view),
            hardware: &core,
        };
        p.show(&mut form, &shown);
        let status = form.find(pactor::STATUS).unwrap().caption();
        assert_eq!(status, "Bereit, DR-9400 Packet, DR-9400 PACTOR");
        let mut read = PactorSettings::default();
        read.read(&form, DeviceClass::Pactor, &core);
        assert_eq!(read, p);
        crate::controls::set_selected(&mut form, pactor::PACKET_RATE, Some(0));
        set_text(&mut form, pactor::TX_DELAY, "99999");
        read.read(&form, DeviceClass::Pactor, &core);
        assert_eq!((read.packet_rate.as_str(), read.tx_delay), ("", 30_000));

        let restart = |new: PactorSettings| {
            needs_restart(&DeviceKind::Pactor(p.clone()), &DeviceKind::Pactor(new))
        };
        assert!(restart(read) && restart(PactorSettings { listen: true, ..p.clone() }));
        let mut other = p.clone();
        other.modem.init.clear();
        other.modem.name = "HF".into();
        assert!(!restart(other));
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
mod tnc_port_tests {
    use super::*;

    /// While the port is typed the dialog passes by the ports of other devices: what it takes
    /// over of one ("COM1") goes again with the next character ("COM10"), what the user enters
    /// stays.
    #[test]
    fn a_port_passed_by_leaves_nothing() {
        let fonts = crate::resources::fonts();
        let load = |unit: &str| Some(crate::forms::by_name(unit)?(i18n::Language::German, &fonts));
        let on = |port: &str, baudrate: u32, rts_cts: bool| {
            let t = TncSettings { port: port.into(), baudrate, rts_cts, ..Default::default() };
            Device::new(DeviceKind::Kiss(t))
        };
        let devices = [on("COM1", 9600, true), on("", 38400, false)];
        let mut form = load(crate::forms::devices::id::FORM).expect("page");
        let mut page = DevicePage::new(&devices, DeviceContext::numbered(2));
        page.fill(&mut form);
        widgets::lists::select_row(form.find_list_mut(LIST).expect("list"), Some(1));
        let (_, mut dialog) = page.properties_clicked(&form, &load).expect("dialog");
        let line = |d: &Control| {
            let rts_cts = checked(d, tnc::RTS_CTS).expect("box");
            (combo_text(d, tnc::BAUD_RATE), rts_cts, text(d, tnc::KISS_PORT).unwrap_or_default())
        };
        let own = line(&dialog);
        assert_eq!(own, ("38400".into(), false, "0".into()));
        let port = |page: &mut DevicePage, dialog: &mut Control, port: &str| {
            set_text(dialog, tnc::PORT, port);
            page.tnc_port_changed(1, dialog);
        };
        port(&mut page, &mut dialog, "COM1");
        assert_eq!(line(&dialog), ("9600".into(), true, "1".into()));
        port(&mut page, &mut dialog, "COM10");
        assert_eq!(line(&dialog), own);
        port(&mut page, &mut dialog, "COM1");
        set_text(&mut dialog, tnc::BAUD_RATE, "19200");
        port(&mut page, &mut dialog, "COM10");
        assert_eq!(line(&dialog), ("19200".into(), false, "0".into()));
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
            "AXIP",
            "AXUDP",
            "AXUDP-Userzugang",
            "Hostmode",
            "IPKISS",
            "KISS seriell",
            "KISS über TCP",
            "PaxNet",
            "Paxon-Port",
            "PC/FlexNet",
            "PR430",
            "SCS PACTOR/PR",
            "Soundmodem",
            "SRP",
            "TNC7multi",
            "Erweiterung",
        ];
        assert_eq!(names, all);
        // FlexNet exists on Windows only
        for system in ["linux", "windows", "macos"] {
            assert_eq!(DeviceClass::Flexnet.offered(system, &[]), system == "windows");
            assert!(!DeviceClass::Agwpe.offered(system, &[DeviceClass::Agwpe]), "a core of before");
            // PaxNet has a window of its own
            assert!(!DeviceClass::Node.offered(system, &[]));
            let own = [DeviceClass::Flexnet, DeviceClass::Node];
            let mut others = DeviceClass::ALL.iter().filter(|c| !own.contains(c));
            assert!(others.all(|c| c.offered(system, &[])));
        }
        // the list of the add dialog is sorted by name; the extensions stand below, with theirs
        assert!(names[..names.len() - 1].is_sorted_by_key(|n| n.to_lowercase()));
        for c in DeviceClass::ALL {
            // a new device is of the class it was asked for
            assert_eq!(DeviceClass::of(&c.new_device()), c);
            assert!(crate::forms::by_name(c.form()).is_some(), "{c:?}: no form {}", c.form());
        }
        let tx_delay = |c: DeviceClass| tnc_on_line(&c.new_device()).map(|t| t.tx_delay);
        assert_eq!([DeviceClass::Sixpack, DeviceClass::Kiss].map(tx_delay), [Some(15), Some(25)]);
        // KISS, 6PACK, SRP, AATiS and Direwolf share a dialog, the others have their own
        assert_eq!(DeviceClass::Kiss.form(), DeviceClass::Sixpack.form());
        assert_eq!(DeviceClass::Kiss.form(), DeviceClass::Srp.form());
        assert_eq!(DeviceClass::Kiss.form(), DeviceClass::Aatis.form());
        assert_eq!(DeviceClass::Kiss.form(), DeviceClass::Direwolf.form());
        let forms: std::collections::BTreeSet<&str> =
            DeviceClass::ALL.iter().map(|c| c.form()).collect();
        assert_eq!(forms.len(), 15);
    }

    /// A running device whose AX.25 page alone has changed takes the new parameters, whatever
    /// its kind: nothing else tells the core.
    #[test]
    fn a_running_device_of_every_kind_takes_new_parameters() {
        let fonts = crate::resources::fonts();
        let load = |unit: &str| Some(crate::forms::by_name(unit)?(i18n::Language::German, &fonts));
        let mut kinds = Vec::new();
        for class in DeviceClass::ALL {
            let device = Device::new(class.new_device());
            let mut ctx = DeviceContext::numbered(1);
            let ready = PortView { status: Some(DeviceStatus::Ready), ..PortView::default() };
            ctx.views.insert(PortId(0), ready);
            let mut form = load(crate::forms::devices::id::FORM).expect("page");
            let mut page = DevicePage::new(&[device], ctx);
            page.fill(&mut form);
            widgets::lists::select_row(form.find_list_mut(LIST).expect("list"), Some(0));
            let Some((_, mut dialog)) = page.properties_clicked(&form, &load) else { continue };
            if dialog.find(ax25_page::MAX_FRAME).is_none() {
                continue;
            }
            // (what the dialog alone changes of a new device is applied before)
            page.properties_closed(&mut form, 0, &dialog, true);
            page.apply(&mut form);
            page.port_status(
                &mut form,
                PortId(0),
                PortView { status: Some(DeviceStatus::Ready), ..PortView::default() },
            );
            set_text(&mut dialog, ax25_page::MAX_FRAME, "2");
            page.properties_closed(&mut form, 0, &dialog, true);
            let ops = page.apply(&mut form);
            assert!(
                matches!(&ops[..], [DeviceOp::SetParams { params, .. }] if params.max_frame == 2),
                "{class:?}: {ops:?}"
            );
            kinds.push(class);
        }
        assert!(kinds.contains(&DeviceClass::Paxon) && kinds.len() > 10, "{kinds:?}");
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

    /// The TNC7multi dialog shows the settings and gives them back, within the limits of the
    /// TNC; the settings know the same speeds as the device.
    #[test]
    fn the_tnc7multi_dialog_shows_and_keeps_the_settings() {
        assert_eq!(config::TNC7MULTI_RATES, devices::tnc7multi::RATES);
        assert_eq!(Tnc7multiSettings::default().baudrate, devices::tnc7multi::BAUDRATE);
        let build = crate::forms::by_name(tnc7::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let t = Tnc7multiSettings {
            port: "COM5".into(),
            baudrate: 115_200,
            rate: 19200,
            modulation: 750,
            tx_filter: 3,
            mute: 100,
            tx_delay: 20,
            persistence: 127,
            slot_time: 5,
            full_duplex: true,
            ..Default::default()
        };
        let shown = Shown {
            class: DeviceClass::Tnc7multi,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
        };
        t.show(&mut form, &shown);
        let mut read = Tnc7multiSettings::default();
        read.read(&form, DeviceClass::Tnc7multi, &NO_HARDWARE);
        assert_eq!((&read, tnc7multi_text(&read).as_str()), (&t, "COM5, 19200 Bd"));
        for (name, text) in [(tnc7::TX_DELAY, "99"), (tnc7::MODULATION, "20"), (tnc7::MUTE, "999")]
        {
            set_text(&mut form, name, text);
        }
        read.read(&form, DeviceClass::Tnc7multi, &NO_HARDWARE);
        assert_eq!((read.tx_delay, read.modulation, read.mute), (51, 100, 255));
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
        };
        d.show(&mut form, &shown);
        assert!(form.caption().starts_with("KISS über TCP"));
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
        let Some(crate::specs::DeviceSpec::Tnc(k, p)) = crate::specs::device_spec(&kind) else {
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
            |a: &AgwpeSettings| match crate::specs::device_spec(&DeviceKind::Agwpe(a.clone())) {
                Some(crate::specs::DeviceSpec::Tnc(devices::tnc::TncKind::Agwpe, p)) => p,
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
        soundmodem_ptt_changed(&mut form, &NO_HARDWARE);
        assert!(form.find(soundmodem::GPIO).expect("gpio").enabled);
        set_selected(&mut form, soundmodem::MODE, Some(1));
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
        let Some(crate::specs::DeviceSpec::Tnc(devices::tnc::TncKind::Soundmodem, p)) =
            crate::specs::device_spec(&kind)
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

    /// The CM108 chips are those of the core's computer, also when it tells them only while the
    /// dialog is open.
    #[test]
    fn the_soundmodem_dialog_lists_the_cm108_of_the_core() {
        let build = crate::forms::by_name(soundmodem::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let s = SoundmodemSettings {
            ptt: config::PttMethod::Cm108,
            ptt_port: "AIOC".into(),
            ..Default::default()
        };
        let shown = Shown {
            class: DeviceClass::Soundmodem,
            status: String::new(),
            state: None,
            view: None,
            hardware: &NO_HARDWARE,
        };
        s.show(&mut form, &shown);
        assert_eq!(items(&form, soundmodem::PTT_PORT), Vec::<String>::new());
        let ports = vec!["COM3".to_string()];
        let cm108 = vec!["C-Media USB Audio Device".to_string(), "AIOC".into()];
        let hardware =
            Hardware { serial_ports: ports.clone(), cm108: cm108.clone(), ..NO_HARDWARE.clone() };
        s.update_ports(&mut form, DeviceClass::Soundmodem, &hardware);
        assert_eq!(items(&form, soundmodem::PTT_PORT), cm108);
        assert_eq!(combo_text(&form, soundmodem::PTT_PORT), "AIOC");
        for (method, listed) in [(1, &ports), (3, &cm108)] {
            set_selected(&mut form, soundmodem::PTT, Some(method));
            soundmodem_ptt_changed(&mut form, &hardware);
            assert_eq!(&items(&form, soundmodem::PTT_PORT), listed);
        }
    }

    /// The balance of the tones, for a core that knows it and at 1200 baud only.
    #[test]
    fn the_soundmodem_dialog_offers_the_balance_of_the_tones() {
        let load = |s: &SoundmodemSettings, hardware: &Hardware| {
            let build = crate::forms::by_name(soundmodem::FORM).expect("form");
            let mut form = build(i18n::Language::German, &crate::resources::fonts());
            let class = DeviceClass::Soundmodem;
            let shown = Shown { class, status: String::new(), state: None, view: None, hardware };
            s.show(&mut form, &shown);
            form
        };
        let state = |f: &Control| {
            let c = f.find(soundmodem::EMPHASIS).expect("emphasis");
            (c.visible, c.enabled)
        };
        let hardware = Hardware { sound_emphasis: true, ..NO_HARDWARE.clone() };
        let mut s = SoundmodemSettings::default();
        assert_eq!(state(&load(&s, &NO_HARDWARE)), (false, true));
        let mut form = load(&s, &hardware);
        assert_eq!(state(&form), (true, true));
        for (typed, read) in [("4", 4), ("-3", -3), ("20", 12), ("-", 12), ("-99", -12)] {
            set_text(&mut form, soundmodem::EMPHASIS, typed);
            s.read(&form, DeviceClass::Soundmodem, &hardware);
            assert_eq!(s.emphasis, read, "{typed}");
        }
        assert_eq!(state(&load(&s, &NO_HARDWARE)), (true, true));
        set_selected(&mut form, soundmodem::MODE, Some(1));
        soundmodem_mode_changed(&mut form);
        assert_eq!(state(&form), (true, false));
        let Some(crate::specs::DeviceSpec::Tnc(_, p)) =
            crate::specs::device_spec(&DeviceKind::Soundmodem(s))
        else {
            panic!("no soundmodem");
        };
        assert_eq!(p.sound.expect("sound").emphasis, -12);
    }

    /// Robust Packet, for a core that has it: without the error correction of the other modes.
    #[test]
    fn the_soundmodem_dialog_offers_robust_packet() {
        let build = crate::forms::by_name(soundmodem::FORM).expect("form");
        let load = |s: &SoundmodemSettings, hardware: &Hardware| {
            let mut form = build(i18n::Language::German, &crate::resources::fonts());
            let class = DeviceClass::Soundmodem;
            let shown = Shown { class, status: String::new(), state: None, view: None, hardware };
            s.show(&mut form, &shown);
            form
        };
        let fec = |f: &Control| f.find(soundmodem::FEC).expect("fec").enabled;
        let mut s = SoundmodemSettings::default();
        assert_eq!(items(&load(&s, &NO_HARDWARE), soundmodem::MODE).len(), 2);
        let hardware = Hardware { robust_packet: true, ..NO_HARDWARE.clone() };
        let mut form = load(&s, &hardware);
        assert!(fec(&form));
        assert_eq!(
            items(&form, soundmodem::MODE)[2..],
            ["Robust Packet R300", "Robust Packet R600"]
        );
        set_selected(&mut form, soundmodem::MODE, Some(3));
        soundmodem_mode_changed(&mut form);
        assert!(!fec(&form));
        s.read(&form, DeviceClass::Soundmodem, &hardware);
        assert_eq!(s.baudrate, 600);
        let form = load(&s, &NO_HARDWARE);
        assert_eq!(selected(&form, soundmodem::MODE), Some(3));
        assert_eq!(soundmodem_text(&s), "default, Robust Packet R600");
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
            let shown = Shown { class, status: String::new(), state: None, view: None, hardware };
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
        soundmodem_ptt_changed(&mut form, &NO_HARDWARE);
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
        let Some(crate::specs::DeviceSpec::Tnc(_, p)) = crate::specs::device_spec(&kind) else {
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
        let spec = |d: &DirewolfSettings| match crate::specs::device_spec(&DeviceKind::Direwolf(
            d.clone(),
        )) {
            Some(crate::specs::DeviceSpec::Tnc(_, p)) => p,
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

    /// So is T3 (@T3, in 10 ms), where a part of a second must not become 0, which switches
    /// the link check off.
    #[test]
    fn t3_in_seconds() {
        let build = crate::forms::by_name(axudp::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        for (stored, shown, t3) in [("18050", "180", 180_500), ("50", "0", 500)] {
            let stored = format!("{}\n@T3 {stored}", ax25::DEFAULT_PARAMS_TEXT);
            show_ax25(&mut form, &stored);
            assert_eq!(text(&form, ax25_page::T3).as_deref(), Some(shown));
            assert_eq!(ax25::Params::parse(&read_ax25(&form, &stored)).t3, t3);
            set_text(&mut form, ax25_page::T3, "90");
            assert_eq!(ax25::Params::parse(&read_ax25(&form, &stored)).t3, 90_000);
        }
    }
}
