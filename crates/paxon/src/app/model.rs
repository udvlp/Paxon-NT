//! What the main window shows, apart from the settings: the channels, which one is active, the
//! ports of the devices.

use crate::forms::main::id as main_win;
use crate::status_text::StatusText;
use paxcore::{ConnStatus, DeviceStatus, StationType};
use widgets::Control;
use widgets::widget::Kind;

use super::actions::{baud_text, percent_text, transfer_text};
use super::channel::Channel;
use super::channels::{link_fields, station_type_text};
use super::images::{channel_image, set_button_image};
use super::ports::Ports;
use super::{App, PortState};

pub(super) struct Model {
    /// The channels with a console, the monitor (0) first.
    pub(super) channels: Vec<Channel>,
    /// The channel shown.
    pub(super) active: usize,
    pub(super) ports: Ports,
}

/// What the main window shows of the model: a function of it, apart from the settings it is
/// given.
impl Model {
    /// A connection is established on the channel.
    pub(super) fn connected(&self, channel: usize) -> bool {
        self.info(channel).is_some_and(|i| i.status == ConnStatus::Connected)
    }

    /// The status bar for the active channel (`monitor`: the settings of the monitor) and the
    /// device state; `shown`: the program shows images.
    pub(super) fn show_status(&self, root: &mut Control, monitor: &config::Monitor, shown: bool) {
        let mut p = vec![String::new(); 10];
        if self.active == 0 {
            p[0] = i18n::channel::MONITOR_CAPTION.text().into();
            p[7] = monitor.ui_destination.clone();
            p[8] = monitor.ui_my_call.clone();
        } else if let Some(info) = self.info(self.active) {
            p[0] = info.status.text().into();
            if info.status != ConnStatus::Disconnected {
                p[8] = info.my_call.clone();
                if info.station_type != StationType::Unknown {
                    p[9] = station_type_text(info.station_type).into();
                }
                if let Some(l) = &self.channels[self.active].link {
                    p[3..8].clone_from_slice(&link_fields(l));
                }
            }
        }
        for (i, s) in p.iter().enumerate() {
            App::set_pane(root, i, |p| p.caption = s.to_string());
        }
        // the device picture's hint; without the images (images.rs) the state as text
        let not_ready: Vec<&PortState> =
            self.ports.states.values().filter(|s| s.status != DeviceStatus::Ready).collect();
        // the short hint before "|"
        let hint =
            if not_ready.is_empty() { i18n::main::HINT_READY } else { i18n::main::HINT_NOT_READY };
        let hint = hint.text().split('|').next().unwrap_or_default();
        App::set_pane(root, 10, |p| p.hint = hint.to_string());
        let text = not_ready
            .first()
            .map(|s| s.status.text())
            .unwrap_or(if self.ports.states.is_empty() { "" } else { DeviceStatus::Ready.text() });
        let caption = if shown { "" } else { text };
        App::set_pane(root, 11, |p| p.caption = caption.to_string());
        let detail: Vec<String> = self
            .ports
            .states
            .values()
            .map(|s| match &s.info {
                Some(i) => format!("{}: {}", i.name, s.text()),
                None => s.text(),
            })
            .collect();
        App::set_pane(root, 11, |p| p.hint = detail.join("\r"));
        super::title_bar::show_ports(root, self.ports.states.values());
    }

    /// The transfer of the active channel (or its log file) and the Stop button.
    pub(super) fn show_transfer(&self, root: &mut Control) {
        let no = self.active;
        let c = self.channel_ui(no);
        let connected = no > 0 && self.connected(no);
        // a transfer with a file: GoText has none, the status stays as it is
        let progress = c.and_then(|c| c.progress.as_ref()).filter(|_| connected);
        // the Stop button: while the transfer can be cancelled
        let busy = connected && c.is_some_and(|c| c.busy);
        if no > 0 {
            let field1 = if let Some(p) = progress {
                transfer_text(p)
            } else {
                c.and_then(|c| c.log.as_ref())
                    .and_then(|(p, _)| p.file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            };
            App::set_pane(root, 1, |p| p.caption = field1);
        }
        let baud = progress.map(|p| p.baud).unwrap_or(0);
        App::set_pane(root, 2, |p| p.caption = baud_text(baud));
        let show = progress.is_some();
        let percent = progress.map(|p| p.percent).unwrap_or(0.0);
        if let Some(g) = root.find_mut(main_win::PROGRESS) {
            g.visible = show;
            if let Kind::Gauge(g) = &mut g.kind {
                g.progress = percent.round() as i64;
            }
        }
        if let Some(l) = root.find_mut(main_win::PROGRESS_TEXT) {
            l.visible = show;
            l.set_caption(&percent_text(percent));
        }
        super::images::stop_image(root, busy);
    }

    /// The symbols of the channel buttons.
    pub(super) fn show_channel_images(&self, root: &mut Control) {
        for (no, c) in self.channels.iter().enumerate().skip(1) {
            let image = channel_image(c.unread, c.info.status, no == self.active);
            set_button_image(root, &super::button_name(no), image);
        }
    }
}
