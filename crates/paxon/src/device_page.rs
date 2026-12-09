//! The device page of the settings dialog with its dialogs: adding a device, the settings of
//! each kind of device and what applying the page does to the running devices.
//!
//! The page keeps the devices as the dialog shows them; each knows the port it runs as in the
//! core (none while added and not applied) and its settings as last applied. Applying gives the
//! settings of the devices in their new order and the commands for the core.

use std::collections::BTreeMap;

use config::{AxudpSettings, Device, DeviceKind, HostmodeSerialSettings, TncSettings};
use paxcore::DeviceStatus;
use widgets::lists::{self, Row};
use widgets::widget::DialogResult;
use widgets::{Control, Fonts};

use crate::controls::{
    checked, combo_text, items, memo_lines, read_number, selected, set_caption, set_checked,
    set_combo_text, set_items, set_memo_lines, set_selected, set_text, set_visible, text,
};
use crate::dialogs::{MsgButton, message_box};
use crate::forms::add_device::id as add_dev;
use crate::forms::ax25_page;
use crate::forms::axudp_device::id as axudp;
use crate::forms::devices::id as dev;
use crate::forms::flexnet_device::id as flexnet;
use crate::forms::hostmode_device::id as hostmode;
use crate::forms::message_box::id as msg_box;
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

/// A kind of device, without its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceClass {
    Sixpack,
    Axudp,
    Hostmode,
    Kiss,
    Flexnet,
}

impl DeviceClass {
    /// The kinds as the add dialog lists them, sorted by name.
    pub const ALL: [DeviceClass; 5] = [
        DeviceClass::Sixpack,
        DeviceClass::Axudp,
        DeviceClass::Hostmode,
        DeviceClass::Kiss,
        DeviceClass::Flexnet,
    ];

    /// The kind of a device of the settings.
    pub fn of(k: &DeviceKind) -> DeviceClass {
        match k {
            DeviceKind::Kiss(_) => DeviceClass::Kiss,
            DeviceKind::Sixpack(_) => DeviceClass::Sixpack,
            DeviceKind::Axudp(_) => DeviceClass::Axudp,
            DeviceKind::Flexnet => DeviceClass::Flexnet,
            DeviceKind::HostmodeSerial(_) => DeviceClass::Hostmode,
        }
    }

    /// The name of the kind, as the lists show it (the same in every language).
    pub fn name(self) -> &'static str {
        match self {
            DeviceClass::Sixpack => "6PACK",
            DeviceClass::Axudp => "AXUDP",
            DeviceClass::Hostmode => "Hostmode",
            DeviceClass::Kiss => "KISS",
            DeviceClass::Flexnet => "PC/FlexNet",
        }
    }

    /// A new device of the kind with its default settings.
    pub fn new_device(self) -> DeviceKind {
        match self {
            DeviceClass::Sixpack => DeviceKind::Sixpack(TncSettings::default()),
            DeviceClass::Axudp => DeviceKind::Axudp(AxudpSettings::default()),
            DeviceClass::Hostmode => DeviceKind::HostmodeSerial(HostmodeSerialSettings::default()),
            DeviceClass::Kiss => DeviceKind::Kiss(TncSettings::default()),
            DeviceClass::Flexnet => DeviceKind::Flexnet,
        }
    }

    /// The form of the settings dialog of the kind.
    pub fn form(self) -> &'static str {
        match self {
            DeviceClass::Kiss | DeviceClass::Sixpack => tnc::FORM,
            DeviceClass::Axudp => axudp::FORM,
            DeviceClass::Flexnet => flexnet::FORM,
            DeviceClass::Hostmode => hostmode::FORM,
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
    pub radio: Vec<(i32, String)>,
    /// What a link device says about itself ("PC/FlexNet Kernel Version 3.3h mit
    /// Digipeater-Modul"); empty before it has.
    pub version: String,
}

/// The running devices when the dialog opens.
#[derive(Clone, Debug, Default)]
pub struct DeviceContext {
    /// The core's port of each device of the settings, in their order.
    pub ports: Vec<u32>,
    /// The next unused port number.
    pub next_port: u32,
    pub views: BTreeMap<u32, PortView>,
}

impl DeviceContext {
    /// The devices numbered as they are in the settings.
    pub fn numbered(count: usize) -> DeviceContext {
        DeviceContext {
            ports: (0..count as u32).collect(),
            next_port: count as u32,
            views: BTreeMap::new(),
        }
    }
}

/// What applying the page asks of the core, in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceOp {
    /// End the port (removed device, or before it starts again).
    Remove { port: u32 },
    /// Start the device `index` of the applied settings as `port`.
    Start { port: u32, index: usize },
    /// New links of the port use these layer 2 parameters (stored notation).
    SetParams { port: u32, ax25: String },
    /// New init commands for the hostmode TNC of the port.
    SetInit { port: u32, lines: Vec<String> },
    /// New deinit commands for the hostmode TNC of the port.
    SetDeinit { port: u32, lines: Vec<String> },
    /// A new keepalive time of the running AXUDP port.
    SetKeepalive { port: u32, seconds: u32 },
}

#[derive(Clone, Debug)]
struct Entry {
    /// The settings as the dialog has them.
    device: Device,
    /// As last applied; None for a device added and not applied.
    applied: Option<DeviceKind>,
    port: Option<u32>,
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
    next_port: u32,
    views: BTreeMap<u32, PortView>,
}

fn tnc_text(t: &TncSettings) -> String {
    if t.port.is_empty() { "-".into() } else { format!("{}, {}", t.port, t.baudrate) }
}

fn hostmode_text(h: &HostmodeSerialSettings) -> String {
    format!("{}, {}", h.port, h.baudrate)
}

/// The ports the hostmode dialog offers: COM1..COM255 on Windows, the serial ports of the
/// computer elsewhere (USB adapters included), the port of the settings always.
fn hostmode_ports(h: &HostmodeSerialSettings) -> (Vec<String>, Option<usize>) {
    if cfg!(windows)
        && let Some(n) = crate::setup::com_number(&h.port)
    {
        let ports = (1..=255).map(|n| format!("COM{n}")).collect();
        return (ports, (1..=255).contains(&n).then(|| n as usize - 1));
    }
    let mut ports = devices::tnc::list_serial_ports();
    let current = crate::setup::hostmode_port(h);
    if !ports.contains(&current) {
        ports.insert(0, current.clone());
    }
    let index = ports.iter().position(|p| *p == current);
    (ports, index)
}

/// The port chosen in the hostmode dialog into the settings: "COMn" with the number as
/// written by Windows, other names as they are.
fn set_hostmode_port(h: &mut HostmodeSerialSettings, name: &str) {
    // the unchanged port stays as it is stored (a COM number shown by its name elsewhere)
    if name == crate::setup::hostmode_port(h) {
        return;
    }
    match crate::setup::com_number(name) {
        Some(n) if cfg!(windows) => h.port = format!("COM{n}"),
        _ if name.is_empty() => {}
        _ => h.port = name.to_string(),
    }
}

/// The rows of the device status window: of each device its kind, parameters and status, as
/// the device page shows them.
pub fn status_rows(devices: &[Device], ctx: DeviceContext) -> Vec<Row> {
    let page = DevicePage::new(devices, ctx);
    page.entries.iter().map(|e| page.row(e)).collect()
}

impl DevicePage {
    pub fn new(devices: &[Device], ctx: DeviceContext) -> DevicePage {
        let mut page = DevicePage {
            entries: Vec::new(),
            deleted: Vec::new(),
            next_port: ctx.next_port,
            views: ctx.views,
        };
        for (i, d) in devices.iter().enumerate() {
            let port = ctx.ports.get(i).copied();
            let mut e = Entry {
                device: d.clone(),
                applied: Some(d.kind.clone()),
                port,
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

    /// The status column: "Inaktiv" for a device that has not run.
    fn status_text(&self, e: &Entry) -> String {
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
            DeviceKind::HostmodeSerial(h) => self.hostmode_param_text(e, h),
            DeviceKind::Axudp(_) | DeviceKind::Flexnet => String::new(),
        }
    }

    /// The parameters of a hostmode device: its port, "-" while it is inactive.
    fn hostmode_param_text(&self, e: &Entry, h: &HostmodeSerialSettings) -> String {
        if e.changed {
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

    fn row(&self, e: &Entry) -> Row {
        Row::new([
            DeviceClass::of(&e.device.kind).name().to_string(),
            e.param_text.clone(),
            self.status_text(e),
        ])
    }

    /// The devices listed, the first selected.
    pub fn fill(&self, page: &mut Control) {
        let rows: Vec<Row> = self.entries.iter().map(|e| self.row(e)).collect();
        if let Some(lv) = page.find_mut(LIST) {
            lv.list.rows = rows;
            let first = (!lv.list.rows.is_empty()).then_some(0);
            lists::select_row(&mut lv.list, first);
            lv.list.focus = first;
        }
    }

    fn refresh(&self, page: &mut Control, i: usize) {
        let row = self.entries.get(i).map(|e| self.row(e));
        if let (Some(row), Some(lv)) = (row, page.find_mut(LIST))
            && let Some(r) = lv.list.rows.get_mut(i)
        {
            r.cells = row.cells;
        }
    }

    fn selected(page: &Control) -> Option<usize> {
        page.find(LIST).and_then(|lv| lists::selected_row(&lv.list))
    }

    fn select(page: &mut Control, i: Option<usize>) {
        if let Some(lv) = page.find_mut(LIST) {
            lists::select_row(&mut lv.list, i);
            lv.list.focus = i;
        }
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
    pub fn ports(&self) -> Vec<Option<u32>> {
        self.entries.iter().map(|e| e.port).collect()
    }

    pub fn next_port(&self) -> u32 {
        self.next_port
    }

    /// "Hinzufügen" clicked: the message when there are as many devices as can be,
    /// else the dialog with the kinds of device (one FlexNet device at most, the removed ones
    /// counted: they still run until applied).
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
        let has_flexnet =
            self.entries.iter().chain(&self.deleted).any(|e| e.device.kind == DeviceKind::Flexnet);
        let classes: Vec<DeviceClass> = DeviceClass::ALL
            .into_iter()
            .filter(|c| !(has_flexnet && *c == DeviceClass::Flexnet))
            .collect();
        let names: Vec<&str> = classes.iter().map(|c| c.name()).collect();
        let mut form = load(add_dev::FORM)?;
        set_items(&mut form, add_dev::KINDS, &names, Some(0));
        Some((DeviceModal::Add(classes), form))
    }

    /// The add dialog closed: the new device appended and selected.
    pub fn add_closed(
        &mut self,
        page: &mut Control,
        classes: &[DeviceClass],
        dialog: &Control,
        ok: bool,
    ) {
        if !ok {
            return;
        }
        let Some(kind) =
            selected(dialog, add_dev::KINDS).and_then(|i| classes.get(i)).map(|c| c.new_device())
        else {
            return;
        };
        let e = Entry {
            device: Device::new(kind),
            applied: None,
            port: None,
            changed: false,
            param_text: String::new(),
        };
        let row = self.row(&e);
        self.entries.push(e);
        if let Some(lv) = page.find_mut(LIST) {
            lv.list.rows.push(row);
        }
        Self::select(page, Some(self.entries.len() - 1));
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
        if e.port.is_some() {
            self.deleted.push(e);
        }
        let n = self.entries.len();
        if let Some(lv) = page.find_mut(LIST)
            && i < lv.list.rows.len()
        {
            lv.list.rows.remove(i);
        }
        let sel = if i < n {
            Some(i)
        } else if i > 0 {
            Some(i - 1)
        } else {
            None
        };
        Self::select(page, sel);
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
        if let Some(lv) = page.find_mut(LIST)
            && j < lv.list.rows.len()
            && i < lv.list.rows.len()
        {
            lv.list.rows.swap(i, j);
        }
        Self::select(page, Some(j));
    }

    /// The settings dialog of the selected device, filled with its settings.
    pub fn properties_clicked(
        &self,
        page: &Control,
        load: &dyn Fn(&str) -> Option<Control>,
    ) -> Option<(DeviceModal, Control)> {
        let i = Self::selected(page)?;
        let e = self.entries.get(i)?;
        let mut form = load(DeviceClass::of(&e.device.kind).form())?;
        let status = self.status_text(e);
        match &e.device.kind {
            DeviceKind::Axudp(a) => {
                set_caption(&mut form, axudp::STATUS, &status);
                set_text(&mut form, axudp::HOST, &a.host);
                set_text(&mut form, axudp::REMOTE_PORT, &a.remote_port.to_string());
                set_text(&mut form, axudp::LOCAL_PORT, &a.local_port.to_string());
                set_text(&mut form, axudp::KEEPALIVE, &a.keepalive.to_string());
                show_ax25(&mut form, &a.parameters);
            }
            DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) => {
                let name = DeviceClass::of(&e.device.kind).name();
                let kiss = matches!(e.device.kind, DeviceKind::Kiss(_));
                let caption = form.caption().replacen("TNC", name, 1);
                form.set_caption(&caption);
                set_caption(&mut form, tnc::DEVICE_PAGE, name);
                set_caption(&mut form, tnc::STATUS, &status);
                let ports = devices::tnc::list_serial_ports();
                let ports: Vec<&str> = ports.iter().map(String::as_str).collect();
                set_items(&mut form, tnc::PORT, &ports, None);
                set_combo_text(&mut form, tnc::PORT, &t.port);
                let bauds: Vec<String> = TNC_BAUDRATES.iter().map(u32::to_string).collect();
                let bauds: Vec<&str> = bauds.iter().map(String::as_str).collect();
                set_items(&mut form, tnc::BAUD_RATE, &bauds, None);
                set_combo_text(&mut form, tnc::BAUD_RATE, &t.baudrate.to_string());
                set_checked(&mut form, tnc::RTS_CTS, t.rts_cts);
                set_text(&mut form, tnc::TX_DELAY, &t.tx_delay.to_string());
                set_text(&mut form, tnc::PERSIST, &t.persistence.to_string());
                set_text(&mut form, tnc::SLOT_TIME, &t.slot_time.to_string());
                set_text(&mut form, tnc::TX_TAIL, &t.tx_tail.to_string());
                set_checked(&mut form, tnc::FULL_DUPLEX, t.full_duplex);
                set_text(&mut form, tnc::KISS_PORT, &t.kiss_port.to_string());
                set_checked(&mut form, tnc::SEND_PARAMS, t.send_params);
                for c in [
                    tnc::TX_TAIL_LABEL,
                    tnc::TX_TAIL,
                    tnc::KISS_PORT_LABEL,
                    tnc::KISS_PORT,
                    tnc::SEND_PARAMS,
                ] {
                    set_visible(&mut form, c, kiss);
                }
                show_ax25(&mut form, &t.parameters);
            }
            DeviceKind::HostmodeSerial(h) => {
                // Windows numbers COM ports up to COM255
                let (ports, port) = hostmode_ports(h);
                let ports: Vec<&str> = ports.iter().map(String::as_str).collect();
                set_items(&mut form, hostmode::PORT, &ports, port);
                // a baud rate not in the list is added, so that OK keeps it
                let mut bauds: Vec<String> =
                    HOSTMODE_BAUDRATES.iter().map(u32::to_string).collect();
                let mut index = HOSTMODE_BAUDRATES.iter().position(|&b| b == h.baudrate);
                if index.is_none() && h.baudrate > 0 {
                    bauds.push(h.baudrate.to_string());
                    index = Some(bauds.len() - 1);
                }
                let bauds: Vec<&str> = bauds.iter().map(String::as_str).collect();
                set_items(&mut form, hostmode::BAUD_RATE, &bauds, index);
                set_memo_lines(&mut form, hostmode::INIT, &h.init);
                set_memo_lines(&mut form, hostmode::DEINIT, &h.deinit);
            }
            DeviceKind::Flexnet => {
                let view = self.view(e);
                let heading = match self.status(e) {
                    // the kernel's version, else the status
                    Some(DeviceStatus::Ready) => view
                        .map(|v| v.version.clone())
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| status.clone()),
                    Some(DeviceStatus::Inactive) | None => {
                        i18n::device::FLEXNET_INACTIVE.text().to_string()
                    }
                    Some(_) => status.clone(),
                };
                set_caption(&mut form, flexnet::HEADING, &heading);
                let channels: Vec<String> = if self.status(e) == Some(DeviceStatus::Ready) {
                    view.map(|v| v.radio.iter().map(|(h, n)| format!("{h} {n}")).collect())
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                let channels: Vec<&str> = channels.iter().map(String::as_str).collect();
                set_items(&mut form, flexnet::CHANNELS, &channels, None);
            }
        }
        Some((DeviceModal::Properties(i), form))
    }

    /// The settings dialog closed: with OK the values of the dialog, checked and limited,
    /// become the device's new settings.
    pub fn properties_closed(&mut self, page: &mut Control, i: usize, dialog: &Control, ok: bool) {
        let Some(e) = self.entries.get_mut(i) else {
            return;
        };
        if ok {
            match &mut e.device.kind {
                DeviceKind::Axudp(a) => {
                    a.host = text(dialog, axudp::HOST).unwrap_or_default().trim().to_string();
                    // every number as `read_number`: the old value for none, else limited
                    let port =
                        |name: &str, old: u32| read_number(dialog, name, old as i64, 1, 65535);
                    a.remote_port = port(axudp::REMOTE_PORT, a.remote_port) as u32;
                    a.local_port = port(axudp::LOCAL_PORT, a.local_port) as u32;
                    a.keepalive = read_number(
                        dialog,
                        axudp::KEEPALIVE,
                        a.keepalive as i64,
                        0,
                        devices::axudp::MAX_KEEPALIVE as i64,
                    ) as u32;
                    a.parameters = read_ax25(dialog, &a.parameters);
                }
                DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) => {
                    t.port = devices::tnc::normalize_port_name(&combo_text(dialog, tnc::PORT));
                    t.baudrate = devices::tnc::parse_clamped(
                        &combo_text(dialog, tnc::BAUD_RATE),
                        t.baudrate as i64,
                        50,
                        4_000_000,
                    ) as u32;
                    t.rts_cts = checked(dialog, tnc::RTS_CTS).unwrap_or(t.rts_cts);
                    let byte =
                        |name: &str, old: u32| read_number(dialog, name, old as i64, 0, 255) as u32;
                    t.tx_delay = byte(tnc::TX_DELAY, t.tx_delay);
                    t.persistence = byte(tnc::PERSIST, t.persistence);
                    t.slot_time = byte(tnc::SLOT_TIME, t.slot_time);
                    t.tx_tail = byte(tnc::TX_TAIL, t.tx_tail);
                    t.full_duplex = checked(dialog, tnc::FULL_DUPLEX).unwrap_or(t.full_duplex);
                    t.kiss_port =
                        read_number(dialog, tnc::KISS_PORT, t.kiss_port as i64, 0, 15) as u32;
                    t.send_params = checked(dialog, tnc::SEND_PARAMS).unwrap_or(t.send_params);
                    t.parameters = read_ax25(dialog, &t.parameters);
                }
                DeviceKind::HostmodeSerial(h) => {
                    // nothing selected: the value stays
                    let ports = items(dialog, hostmode::PORT);
                    if let Some(p) = selected(dialog, hostmode::PORT).and_then(|i| ports.get(i)) {
                        set_hostmode_port(h, p);
                    }
                    let bauds = items(dialog, hostmode::BAUD_RATE);
                    if let Some(b) =
                        selected(dialog, hostmode::BAUD_RATE).and_then(|i| bauds.get(i))
                    {
                        h.baudrate = b.parse().unwrap_or(38400);
                    }
                    h.init = memo_lines(dialog, hostmode::INIT);
                    h.deinit = memo_lines(dialog, hostmode::DEINIT);
                }
                DeviceKind::Flexnet => {}
            }
            if !matches!(e.device.kind, DeviceKind::Flexnet) {
                e.changed = true;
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

    /// A port's state changed.
    pub fn port_status(&mut self, page: &mut Control, port: u32, view: PortView) {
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
    /// that is not ready or whose connection changed starts again, one added starts; otherwise
    /// new links use the new layer 2 parameters and a hostmode TNC gets its new init commands.
    /// Returns what the core is to do; `devices()` and `ports()` give the settings and ports in
    /// the new order.
    pub fn apply(&mut self, page: &mut Control) -> Vec<DeviceOp> {
        let mut ops = Vec::new();
        for e in self.deleted.drain(..) {
            if let Some(port) = e.port {
                ops.push(DeviceOp::Remove { port });
            }
        }
        for i in 0..self.entries.len() {
            let ready = self.status(&self.entries[i]) == Some(DeviceStatus::Ready);
            let e = &mut self.entries[i];
            let port = match e.port {
                Some(p) => p,
                None => {
                    let p = self.next_port;
                    self.next_port += 1;
                    e.port = Some(p);
                    ops.push(DeviceOp::Start { port: p, index: i });
                    e.applied = Some(e.device.kind.clone());
                    e.changed = false;
                    continue;
                }
            };
            let old = e.applied.clone().unwrap_or_else(|| e.device.kind.clone());
            let new = &e.device.kind;
            let restart = !ready || (e.changed && needs_restart(&old, new));
            if restart {
                ops.push(DeviceOp::Remove { port });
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
                    _ => {
                        if let (DeviceKind::Axudp(a), DeviceKind::Axudp(b)) = (&old, new)
                            && a.keepalive != b.keepalive
                        {
                            ops.push(DeviceOp::SetKeepalive { port, seconds: b.keepalive });
                        }
                        if let (Some(a), Some(b)) = (ax25_text(&old), ax25_text(new))
                            && a != b
                        {
                            ops.push(DeviceOp::SetParams { port, ax25: b.to_string() });
                        }
                    }
                }
            }
            e.applied = Some(e.device.kind.clone());
            e.changed = false;
        }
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
        ops
    }
}

/// The layer 2 parameters of a device with Paxon's own AX.25.
fn ax25_text(k: &DeviceKind) -> Option<&str> {
    match k {
        DeviceKind::Axudp(a) => Some(&a.parameters),
        DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) => Some(&t.parameters),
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
        _ => match (device_spec(old), device_spec(new)) {
            (Some(DeviceSpec::Axudp(a)), Some(DeviceSpec::Axudp(b))) => a.needs_restart(&b),
            (Some(DeviceSpec::Tnc(k, a)), Some(DeviceSpec::Tnc(l, b))) => {
                k != l || a.needs_restart(&b)
            }
            _ => true,
        },
    }
}

/// The stored layer 2 parameters in the fields of the AX.25 page.
pub fn show_ax25(form: &mut Control, stored: &str) {
    let p = ax25::Params::parse(stored);
    set_text(form, ax25_page::MAX_FRAME, &p.max_frame.to_string());
    set_text(form, ax25_page::RTT, &p.irtt.to_string());
    set_text(form, ax25_page::TRIES, &p.n2.to_string());
    set_text(form, ax25_page::T2, &p.t2.to_string());
    set_text(form, ax25_page::T3, &(p.t3 / 1000).to_string());
    set_text(form, ax25_page::I_POLL, &p.ipoll.to_string());
    set_text(form, ax25_page::MAX_LINKS, &p.max_links.to_string());
    set_checked(form, ax25_page::DIGIPEAT, p.digipeat);
    set_checked(form, ax25_page::UI_POLL, p.ui_poll);
}

/// The fields of the AX.25 page as stored text (one parameter per line); a field that is no
/// number keeps the value of `old`, the others are limited to their range.
pub fn read_ax25(form: &Control, old: &str) -> String {
    let mut p = ax25::Params::parse(old);
    let n = |name: &str, old: i64, min: i64, max: i64| read_number(form, name, old, min, max);
    p.max_frame = n(ax25_page::MAX_FRAME, p.max_frame as i64, 1, 7) as u32;
    p.irtt = n(ax25_page::RTT, p.irtt as i64, MIN_RTT, MAX_RTT) as u32;
    p.n2 = n(ax25_page::TRIES, p.n2 as i64, 0, 127) as u32;
    p.t2 = n(ax25_page::T2, p.t2 as i64, 10, MAX_T2) as u32;
    p.t3 = n(ax25_page::T3, (p.t3 / 1000) as i64, 0, MAX_T3) as u32 * 1000;
    p.ipoll = n(ax25_page::I_POLL, p.ipoll as i64, 0, ax25::MAX_INFO as i64 + 1) as usize;
    p.max_links = n(ax25_page::MAX_LINKS, p.max_links as i64, 1, 100) as usize;
    p.digipeat = checked(form, ax25_page::DIGIPEAT).unwrap_or(p.digipeat);
    p.ui_poll = checked(form, ax25_page::UI_POLL).unwrap_or(p.ui_poll);
    p.to_text()
}

/// Selects item `i` of the add dialog's list (for tests and the keyboard).
pub fn select_class(dialog: &mut Control, i: usize) {
    set_selected(dialog, add_dev::KINDS, Some(i));
}

#[cfg(test)]
mod hostmode_port_tests {
    use super::*;

    #[test]
    fn hostmode_port_by_number_or_name() {
        let mut h = HostmodeSerialSettings::default();
        // a USB adapter by its name
        set_hostmode_port(&mut h, "/dev/ttyUSB0");
        assert_eq!(h.port, "/dev/ttyUSB0");
        assert_eq!(crate::setup::hostmode_port(&h), "/dev/ttyUSB0");
        assert_eq!(hostmode_text(&h), "/dev/ttyUSB0, 38400");
        let (ports, index) = hostmode_ports(&h);
        assert_eq!(index.map(|i| ports[i].as_str()), Some("/dev/ttyUSB0"));
        // nothing chosen: the port stays
        set_hostmode_port(&mut h, "");
        assert_eq!(h.port, "/dev/ttyUSB0");
        if cfg!(windows) {
            // a COM port is stored as "COMn"
            set_hostmode_port(&mut h, "COM4");
            assert_eq!(h.port, "COM4");
            assert_eq!(hostmode_text(&h), "COM4, 38400");
            let (ports, index) = hostmode_ports(&h);
            assert_eq!((ports.len(), index), (255, Some(3)));
        }
    }
}

#[cfg(test)]
mod device_class_tests {
    use super::*;

    #[test]
    fn every_class_has_its_name_device_and_form() {
        let names: Vec<&str> = DeviceClass::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(names, ["6PACK", "AXUDP", "Hostmode", "KISS", "PC/FlexNet"]);
        // the list of the add dialog is sorted by name
        assert!(names.is_sorted());
        for c in DeviceClass::ALL {
            // a new device is of the class it was asked for
            assert_eq!(DeviceClass::of(&c.new_device()), c);
            assert!(crate::forms::by_name(c.form()).is_some(), "{c:?}: no form {}", c.form());
        }
        // KISS and 6PACK share a dialog, the others have their own
        assert_eq!(DeviceClass::Kiss.form(), DeviceClass::Sixpack.form());
        let forms: std::collections::BTreeSet<&str> =
            DeviceClass::ALL.iter().map(|c| c.form()).collect();
        assert_eq!(forms.len(), 4);
    }
}
