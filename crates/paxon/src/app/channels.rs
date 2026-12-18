//! The channels in the main window: switching the active channel, the channel buttons, the
//! status bar and the output to the consoles.

use paxcore::{
    ChannelInfo, ConnStatus, DeviceStatus, LinkStatus, OutputKind, StationType, StatusText,
};
use services::sounds::SoundEvent;
use widgets::Control;
use widgets::widget::{self, Kind};
use widgets::window::Context;

use paxon::forms::main::id as main_win;

use super::main_action::{self, FocusTarget};
use super::main_window::{CHANNEL_TOOLBAR, free_caption};
use super::{App, MONITOR_VIEW, PortState, button_name, console_name, input_name};

impl App {
    /// The active channel and whether it has a connection (`PacketConnection` assigned in
    /// Delphi: from the connect until the link is gone).
    pub(super) fn active_connection(&self) -> (usize, bool) {
        let no = self.active;
        let status = self.info(no).map(|i| i.status).unwrap_or_default();
        (no, status != ConnStatus::Disconnected)
    }

    /// After the core's events: a connection set up or ended on the active channel, which is
    /// still the active one (`EstablishConnection`, `Disconnected`, `Restored`), disables
    /// Cut, Copy, Paste and Delete until the focus moves again (`UpdateActions (nil)`: no
    /// control sent it). A channel switch sets them by the focus it moves (`focus_input`).
    pub(super) fn connection_changed_edit_actions(&self, cx: &mut Context, before: (usize, bool)) {
        if self.active_connection() == before || self.active != before.0 {
            return;
        }
        // no control has told the state of its edit actions
        if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id))
            && let Some(s) = main_action::edit_states(FocusTarget::Other, true)
        {
            main_action::apply_edit_states(root, &s);
        }
    }

    /// The control showing the console of channel `no`.
    pub(super) fn console_of(&self, no: usize) -> String {
        if no == 0 && self.active == 0 { MONITOR_VIEW.into() } else { console_name(no) }
    }

    /// The end of a channel switch: the focus goes to the input line of the current channel,
    /// or, with `wizard`, to its send wizard if that is open (it comes to the front);
    /// nothing changes while the wizard is open otherwise.
    pub(super) fn focus_input(&mut self, cx: &mut Context, wizard: bool) {
        let no = self.active;
        if let Some(id) = self.send_dialog_of(no) {
            if wizard {
                cx.bring_to_front(id);
            }
            return;
        }
        let Some(id) = cx.find(main_win::FORM) else {
            return;
        };
        cx.set_focus(id, &input_name(no));
        if let Some(root) = cx.get(id) {
            self.update_edit_actions(root, &input_name(no));
        }
    }

    pub(super) fn activate(&mut self, cx: &mut Context, no: usize) {
        if no == self.active {
            // the active channel's button clicked again: back to its input line
            self.focus_input(cx, true);
            return;
        }
        if no > self.channel_count() {
            return;
        }
        let Some(id) = cx.find(main_win::FORM) else {
            return;
        };
        self.shared.play(SoundEvent::ChannelSwitch, None);
        let fonts = cx.fonts();
        let old = self.active;
        let Some(root) = cx.get(id) else { return };
        // the monitor console moves to the output panel and back
        if old == 0 || no == 0 {
            let (from, to) = if no == 0 {
                (console_name(0), MONITOR_VIEW.to_string())
            } else {
                (MONITOR_VIEW.to_string(), console_name(0))
            };
            let buf = root.find_mut(&from).and_then(|c| c.console.take());
            if let Some(c) = root.find_mut(&to) {
                c.console = buf;
            }
        }
        // the monitor left: back in its panel at the end
        if old == 0 && no != 0 {
            let fonts = cx.fonts();
            if let Some(c) = cx.get(id).and_then(|r| r.find_mut(&console_name(0))) {
                let face = c.face(fonts);
                let view = widgets::console::View::new(
                    widgets::Rect::new(0, 0, c.rect.w, c.rect.h),
                    &face,
                );
                if let Some(buf) = c.console.as_mut() {
                    buf.scroll_bottom(&view);
                }
            }
        }
        let Some(root) = cx.get(id) else { return };
        let show = |root: &mut Control, name: &str, on: bool| {
            if let Some(c) = root.find_mut(name) {
                c.visible = on;
            }
        };
        let view = |n: usize| {
            if n == 0 { MONITOR_VIEW.to_string() } else { console_name(n) }
        };
        Self::check_channel_button(root, old, false);
        Self::check_channel_button(root, no, true);
        show(root, &view(old), false);
        show(root, &input_name(old), false);
        self.active = no;
        self.mark_read(no);
        show(root, &view(no), true);
        show(root, &input_name(no), true);
        root.layout(fonts);
        self.status_update(root);
        self.update_images(root);
        self.focus_input(cx, true);
        self.find_channel_changed(cx);
        self.inspector_wake(cx);
    }

    /// Changes pane `panel` of the status bar.
    pub(super) fn set_pane(root: &mut Control, panel: usize, f: impl FnOnce(&mut widget::Pane)) {
        if let Some(Kind::StatusBar(panes)) =
            root.find_mut(main_win::STATUS_BAR).map(|b| &mut b.kind)
            && let Some(pane) = panes.get_mut(panel)
        {
            f(pane);
        }
    }

    /// The status bar for the active channel and the device state.
    pub(super) fn status_update(&self, root: &mut Control) {
        let mut p = vec![String::new(); 9];
        if self.active == 0 {
            p[0] = i18n::channel::MONITOR_CAPTION.text().into();
            p[7] = self.config.monitor.ui_destination.clone();
            p[8] = self.config.monitor.ui_my_call.clone();
        } else if let Some(info) = self.info(self.active) {
            p[0] = info.status.text().into();
            if info.status != ConnStatus::Disconnected {
                p[8] = info.my_call.clone();
                if let Some(l) = &self.channels[self.active].link {
                    p[3..8].clone_from_slice(&link_fields(l));
                }
            }
        }
        for (i, s) in p.iter().enumerate() {
            Self::set_pane(root, i, |p| p.caption = s.to_string());
        }
        // the device picture's hint; without the images (images.rs) the state as text
        let not_ready: Vec<&PortState> =
            self.ports.states.values().filter(|s| s.status != DeviceStatus::Ready).collect();
        // the short hint before "|"
        let hint =
            if not_ready.is_empty() { i18n::main::HINT_READY } else { i18n::main::HINT_NOT_READY };
        let hint = hint.text().split('|').next().unwrap_or_default();
        Self::set_pane(root, 9, |p| p.hint = hint.to_string());
        let text = not_ready
            .first()
            .map(|s| s.status.text())
            .unwrap_or(if self.ports.states.is_empty() { "" } else { DeviceStatus::Ready.text() });
        let caption = if self.images.shown { "" } else { text };
        Self::set_pane(root, 10, |p| p.caption = caption.to_string());
        let detail: Vec<String> = self
            .ports
            .states
            .values()
            .map(|s| match &s.info {
                Some(i) => format!("{}: {}", i.name, s.text),
                None => s.text.clone(),
            })
            .collect();
        Self::set_pane(root, 10, |p| p.hint = detail.join("\r"));
        self.ui_status(root);
    }

    /// The active channel's button is down.
    fn check_channel_button(root: &mut Control, no: usize, on: bool) {
        if let Some(b) = root
            .bar_mut(CHANNEL_TOOLBAR)
            .and_then(|bar| bar.items.iter_mut().find(|b| b.name == button_name(no)))
        {
            b.checked = on;
        }
    }

    /// The caption and hint of a channel button; `shown`: the program shows images.
    pub(super) fn update_button(
        root: &mut Control,
        info: &ChannelInfo,
        name: Option<&str>,
        shown: bool,
    ) {
        let Some(bar) = root.bar_mut(CHANNEL_TOOLBAR) else {
            return;
        };
        let Some(b) = bar.items.iter_mut().find(|b| b.name == button_name(info.channel)) else {
            return;
        };
        if info.channel == 0 {
            return;
        }
        if info.status == ConnStatus::Disconnected {
            b.caption = free_caption(info.channel, shown);
            b.hint.clear();
        } else {
            // the call; the number as well where no symbol shows the
            // channel's button
            let caption =
                if shown { info.call.clone() } else { format!("{} {}", info.channel, info.call) };
            b.caption = caption;
            let path = if info.digis.is_empty() {
                info.call.clone()
            } else {
                format!("{} {}", info.call, info.digis)
            };
            // the name of the station database, "unknown" without an entry
            use i18n::channel as C;
            let name = name.unwrap_or(C::UNKNOWN_NAME.text());
            b.hint = format!(
                "{path}\r{}: {name}\r{}: {}",
                C::NAME.text(),
                C::TYPE.text(),
                station_type_text(info.station_type)
            );
        }
    }

    pub(super) fn write(&self, root: &mut Control, channel: usize, kind: OutputKind, text: &str) {
        if let Some(buf) = root.find_mut(&self.console_of(channel)).and_then(|c| c.console.as_mut())
        {
            buf.text_color = palette_index(kind);
            buf.write(&text.replace('\n', "\r\n"));
        }
    }
}

/// The index of the console palette in which text of a kind is written.
fn palette_index(kind: OutputKind) -> u8 {
    match kind {
        OutputKind::Received | OutputKind::MonitorRx => 10,
        OutputKind::Sent | OutputKind::MonitorTx => 1,
        OutputKind::Status => 15,
        OutputKind::Info => 8,
        OutputKind::MonitorText => 5,
        OutputKind::MonitorLocal => 6,
    }
}

/// Fields 3 to 7 of the status bar for a link (ChannelU `UpdateStatusLine`): tries,
/// unacknowledged frames, T1 ("dama" for 0), max frame and the link state. Delphi blanks a
/// field whose value is not known yet; until the first link status there is none here (the
/// fields stay blank), and a device that does not report T1 or max frame leaves them blank.
fn link_fields(l: &LinkStatus) -> [String; 5] {
    [
        format!("T{}", l.tries),
        if l.unack < 100 { format!("U{}", l.unack) } else { l.unack.to_string() },
        match l.frack {
            None => String::new(),
            Some(0) => "dama".into(),
            Some(f) => format!("F{f}"),
        },
        l.max_frame.map(|m| format!("M{m}")).unwrap_or_default(),
        l.state_text(),
    ]
}

fn station_type_text(t: StationType) -> &'static str {
    use i18n::interfaces as I;
    match t {
        StationType::Unknown => I::STATION_TYPE_AUTOMATIC,
        StationType::Digi => I::STATION_TYPE_NODE,
        StationType::Box => I::STATION_TYPE_MAILBOX,
        StationType::Convers => I::STATION_TYPE_CONVERS,
        StationType::Terminal => I::STATION_TYPE_TERMINAL,
        StationType::Cluster => I::STATION_TYPE_CLUSTER,
    }
    .text()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_fields_of_the_status_bar() {
        let flags = paxcore::LinkFlags {
            phase: paxcore::LinkPhase::Reject,
            busy: false,
            remote_busy: true,
        };
        let l = LinkStatus { flags, unack: 3, tries: 2, frack: Some(4), max_frame: Some(7) };
        assert_eq!(link_fields(&l), ["T2", "U3", "F4", "M7", "reject rbusy"]);
        let l = LinkStatus { unack: 120, frack: Some(0), max_frame: Some(0), ..l };
        assert_eq!(link_fields(&l)[1..4], ["120", "dama", "M0"]);
        let l = LinkStatus { frack: None, max_frame: None, ..l };
        assert_eq!(link_fields(&l)[2..4], ["", ""]);
    }
}
