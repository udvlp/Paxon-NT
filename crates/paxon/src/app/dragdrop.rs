//! Files and text dragged onto the main window from other programs: a drop on
//! a channel button goes to that channel, on a console to the current one, and only to a
//! connected channel. Resting on a channel button for a moment while dragging switches to its
//! channel. An open send wizard takes a drop on itself.

use portable::time::{Duration, Instant};
use std::path::PathBuf;

use widgets::window::{Context, Flow};

use crate::forms::main::id as main_win;

use super::{App, MONITOR_VIEW};
use crate::Forms;

/// How long something dragged rests on a channel button before it switches to its channel.
const SWITCH_AFTER: Duration = Duration::from_millis(200);

/// What was dropped.
pub(super) enum Dropped<'a> {
    Files(&'a [PathBuf]),
    Text(&'a str),
}

/// The channel of a channel button (`ChannelButtonNN`).
fn button_channel(target: &str) -> Option<usize> {
    target.strip_prefix(main_win::CHANNEL_BUTTON_PREFIX).and_then(|n| n.parse().ok())
}

/// Whether `target` is a console (the channels' and the monitor's).
fn is_console(target: &str) -> bool {
    target == MONITOR_VIEW
        || target.strip_prefix(main_win::CONSOLE_PREFIX).is_some_and(|n| n.parse::<usize>().is_ok())
}

/// The channel a drop on `target` goes to, `active` being the current one: a channel button's
/// channel, the current one on a console; None elsewhere. Without a target: on Windows (OLE
/// gives the place) none, as Delphi takes drops only on the channel buttons and the consoles;
/// elsewhere the place is not known and the current channel takes it.
fn drop_place(target: Option<&str>, active: usize) -> Option<usize> {
    match target {
        None => (!cfg!(windows)).then_some(active),
        Some(t) => match button_channel(t) {
            Some(n) => Some(n),
            None => is_console(t).then_some(active),
        },
    }
}

impl App {
    /// The channel a drop on `target` goes to (`drop_place`); None for a channel that is not
    /// connected (DROPEFFECT_NONE).
    fn drop_channel(&self, target: Option<&str>) -> Option<usize> {
        let no = drop_place(target, self.model.active)?;
        let connected =
            self.model.info(no).is_some_and(|i| i.status == paxcore::ConnStatus::Connected);
        (no != 0 && connected).then_some(no)
    }

    /// A channel button switches to its channel once the mouse has rested
    /// on it for a moment (once per button entered); `Flow::TakeDrop` where a drop is taken.
    pub(super) fn drag_over(&mut self, cx: &mut Context, target: Option<&str>) -> Flow {
        let button =
            target.and_then(button_channel).filter(|&n| n > 0 && n <= self.model.channel_count());
        match (button, self.drag_hover) {
            (Some(n), Some((h, since, switched))) if h == n => {
                if !switched && since.elapsed() >= SWITCH_AFTER {
                    self.drag_hover = Some((n, since, true));
                    if n != self.model.active {
                        self.activate(cx, n);
                    }
                }
            }
            (Some(n), _) => self.drag_hover = Some((n, Instant::now(), false)),
            (None, _) => self.drag_hover = None,
        }
        if self.drop_channel(target).is_some() { Flow::TakeDrop } else { Flow::Continue }
    }

    /// A drop: the main window comes back and to the front, the channel
    /// becomes the current one and its send wizard gets the files or the text.
    pub(super) fn dropped(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        what: Dropped,
        target: Option<&str>,
    ) {
        self.drag_hover = None;
        let Some(no) = self.drop_channel(target) else { return };
        let main = cx.form();
        cx.restore(main);
        cx.bring_to_front(main);
        self.activate(cx, no);
        match what {
            Dropped::Files(files) => self.send_dropped(forms, cx, no, files),
            Dropped::Text(text) => self.send_dropped_text(forms, cx, no, text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets() {
        assert_eq!(button_channel(&main_win::channel_button(3)), Some(3));
        assert_eq!(button_channel(main_win::CHANNEL_BAR), None);
        assert!(is_console(&main_win::console(0)) && is_console(&main_win::console(12)));
        assert!(is_console(MONITOR_VIEW));
        let panel = format!("{}panel", main_win::CONSOLE_PREFIX);
        assert!(!is_console(&panel) && !is_console(&main_win::input_line(1)));
    }

    #[test]
    fn drops_go_to_buttons_and_consoles_only() {
        assert_eq!(drop_place(Some(&main_win::channel_button(3)), 2), Some(3));
        assert_eq!(drop_place(Some(&main_win::console(5)), 2), Some(2));
        assert_eq!(drop_place(Some(MONITOR_VIEW), 2), Some(2));
        assert_eq!(drop_place(Some(&main_win::input_line(2)), 2), None);
        assert_eq!(drop_place(Some(main_win::CHANNEL_BAR), 2), None);
        let unknown = if cfg!(windows) { None } else { Some(2) };
        assert_eq!(drop_place(None, 2), unknown);
    }
}
