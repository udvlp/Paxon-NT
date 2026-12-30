//! Notifications of the system (Settings › Sounds): what happens on the channels while no
//! window of the program is in front. A click on one brings the window up with its channel.

use portable::time::{Duration, Instant};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use services::notify::{Clicked, Note};
use services::sounds::SoundEvent;
use widgets::window::Context;

use super::App;
use crate::forms::main::id as main_win;
use portable::Every as Ticker;

/// How long received text is collected before its notification.
const COLLECT: Duration = Duration::from_secs(2);
/// The least time between two notifications of text on a channel.
const TEXT_AGAIN: Duration = Duration::from_secs(60);
/// How much of a text is kept (characters); the systems show less.
const MAX_TEXT: usize = 300;

/// The events there are notifications of.
pub fn notifies(event: SoundEvent) -> bool {
    use SoundEvent::*;
    matches!(
        event,
        ConnectedOut
            | ConnectedIn
            | Disconnected
            | LinkFailure
            | Ring
            | RxActive
            | RxInactive
            | TransferSuccess
            | TransferCancel
            | TransferError
    )
}

/// The text received on a channel, not shown yet.
struct Text {
    text: String,
    /// When it is shown.
    due: Instant,
}

#[derive(Default)]
pub(super) struct Notes {
    /// By channel.
    texts: BTreeMap<usize, Text>,
    /// When a notification of text on a channel was shown last.
    shown: BTreeMap<usize, Instant>,
    /// Wakes the program while text waits.
    ticker: Option<Ticker>,
    /// The channel of the notification clicked on, told by another thread.
    clicked: Arc<Mutex<Option<usize>>>,
    /// Something was shown since the program was last in front.
    any: bool,
}

impl Notes {
    /// Text on `channel`, to be shown together with what follows it at once, and not sooner
    /// than [`TEXT_AGAIN`] after the last.
    fn collect(&mut self, channel: usize, text: &str, now: Instant) {
        let again = self.shown.get(&channel).map(|&t| t + TEXT_AGAIN);
        let t = self.texts.entry(channel).or_insert_with(|| Text {
            text: String::new(),
            due: again.map_or(now + COLLECT, |a| a.max(now + COLLECT)),
        });
        let left = MAX_TEXT.saturating_sub(t.text.chars().count());
        t.text.extend(text.chars().take(left));
    }

    /// The texts whose time has come.
    fn due(&mut self, now: Instant) -> Vec<(usize, String)> {
        let due: Vec<usize> =
            self.texts.iter().filter(|(_, t)| t.due <= now).map(|(&c, _)| c).collect();
        due.into_iter()
            .filter_map(|c| {
                self.shown.insert(c, now);
                Some((c, self.texts.remove(&c)?.text))
            })
            .collect()
    }

    /// Another core: its channels are others.
    pub(super) fn forget(&mut self) {
        self.texts.clear();
        self.shown.clear();
        self.ticker = None;
    }
}

impl App {
    /// Shows a notification of `event` for a connection with `call`, if it is wanted and the
    /// program is not in front.
    pub(super) fn note(&mut self, cx: &Context, event: SoundEvent, call: Option<&str>) {
        // (that of received text shows the text, see `note_text`)
        let text = matches!(event, SoundEvent::RxActive | SoundEvent::RxInactive);
        if cx.program_active() || !self.config.notifies(event) || !notifies(event) || text {
            return;
        }
        let channel = call
            .and_then(|c| {
                (1..=self.model.channel_count())
                    .find(|&n| self.model.info(n).is_some_and(|i| i.call == c))
            })
            .unwrap_or(self.model.active);
        self.show_note(channel, call, crate::sound_scheme::event_name(event).to_string());
    }

    /// Text received on `channel`: its notification comes a little later, with what follows.
    pub(super) fn note_text(&mut self, cx: &Context, event: SoundEvent, no: usize, text: &str) {
        if cx.program_active() || !self.config.notifies(event) {
            return;
        }
        self.ui.notes.collect(no, text, Instant::now());
        if self.ui.notes.ticker.is_none() {
            let wake = self.wake.clone();
            self.ui.notes.ticker = Ticker::start("notifications wait", COLLECT / 4, move || wake());
        }
    }

    fn show_note(&mut self, channel: usize, call: Option<&str>, text: String) {
        let call = call.filter(|c| !c.is_empty()).map(str::to_string);
        let title = match call {
            Some(c) => match self.station_name(&c) {
                Some(name) if !name.is_empty() => format!("{c} ({name})"),
                _ => c,
            },
            None => "Paxon".into(),
        };
        let (at, wake) = (self.ui.notes.clicked.clone(), self.wake.clone());
        let clicked: Clicked = Arc::new(move |channel| {
            *at.lock().unwrap_or_else(PoisonError::into_inner) = Some(channel);
            wake();
        });
        self.ui.notes.any = true;
        self.ui.host.show_note(Note { title, text, channel }, clicked);
    }

    /// Shows the text that has waited long enough; a notification clicked on brings up its
    /// channel.
    pub(super) fn notes_wake(&mut self, cx: &mut Context) {
        self.notes_due(cx, Instant::now());
        let clicked = self.ui.notes.clicked.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(channel) = clicked
            && let Some(main) = cx.find(main_win::FORM)
        {
            if channel != self.model.active {
                self.activate(cx, channel);
            }
            cx.restore(main);
        }
    }

    pub(super) fn notes_due(&mut self, cx: &Context, now: Instant) {
        if self.ui.notes.texts.is_empty() {
            return;
        }
        if cx.program_active() {
            self.notes_seen();
            return;
        }
        for (channel, text) in self.ui.notes.due(now) {
            let call = self.model.info(channel).map(|i| i.call.clone());
            self.show_note(channel, call.as_deref(), text);
        }
        if self.ui.notes.texts.is_empty() {
            self.ui.notes.ticker = None;
        }
    }

    /// The program is in front: the user sees what there is.
    pub(super) fn notes_seen(&mut self) {
        self.ui.notes.forget();
        if std::mem::take(&mut self.ui.notes.any) {
            self.ui.host.clear_notes();
        }
    }
}
