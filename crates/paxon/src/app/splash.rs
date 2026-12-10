//! The splash screen: shown while the program starts if `general.splash_screen` is set, with
//! the logo, the version and the step of the start being done; it closes 1.5 s after the start
//! is done. It opens before the main window (AppEvent::Starting); the start runs while it is
//! shown (AppEvent::Preparing), each step drawn at once.

use std::time::{Duration, Instant};

use paxcore::Waker;
use widgets::widget::DialogResult;
use widgets::window::{Context, FormId};

use crate::Forms;
use paxon::forms::splash::id as splash_win;

/// How long the splash screen stays after the start.
const SHOWN_FOR: Duration = Duration::from_millis(1500);

#[derive(Debug, Default)]
pub enum Splash {
    /// No splash screen (switched off, or closed).
    #[default]
    Off,
    /// Shown while the program starts.
    Starting(FormId),
    /// Shown until the instant (the start is done).
    Shown(FormId, Instant),
}

/// Wakes the event loop after `after` (from a thread of its own).
fn wake_after(wake: Waker, after: Duration) -> bool {
    std::thread::Builder::new()
        .name("splash".into())
        .spawn(move || {
            std::thread::sleep(after);
            wake();
        })
        .is_ok()
}

impl Splash {
    /// Shows the splash screen if `enabled`, with the first step of the start.
    pub fn open(enabled: bool, forms: &Forms, cx: &mut Context) -> Splash {
        if !enabled {
            return Splash::Off;
        }
        let Ok(mut d) = forms.live_form(splash_win::FORM, None, cx.fonts()) else {
            return Splash::Off;
        };
        fill(cx.fonts(), &mut d);
        let main = cx.form();
        Splash::Starting(cx.show_owned(main, d))
    }

    /// The step of the start, drawn at once.
    pub fn status(&self, cx: &mut Context, text: &str) {
        if let Splash::Starting(id) = *self
            && let Some(d) = cx.get(id)
        {
            super::ui::set_caption(d, splash_win::STATUS, text);
            cx.update(id);
        }
    }

    /// The start is done: it closes 1.5 s later; at once after a
    /// failed start (`ok` false).
    pub fn ready(&mut self, cx: &mut Context, ok: bool, wake: Waker) {
        let Splash::Starting(id) = *self else { return };
        if !ok {
            cx.close(id, DialogResult::Cancel);
            *self = Splash::Off;
            return;
        }
        self.status(cx, i18n::tr!(i18n::main::READY));
        wake_after(wake, SHOWN_FOR + Duration::from_millis(20));
        *self = Splash::Shown(id, Instant::now() + SHOWN_FOR);
    }

    /// At each wake of the event loop: closes the splash screen once its time is up.
    pub fn wake(&mut self, cx: &mut Context) {
        if let Splash::Shown(id, until) = *self
            && Instant::now() >= until
        {
            cx.close(id, DialogResult::Cancel);
            *self = Splash::Off;
        }
    }
}

/// The version, the first step of the start and the logo.
fn fill(fonts: &widgets::Fonts, d: &mut widgets::Control) {
    super::ui::set_caption(d, splash_win::VERSION, &paxon::version::release());
    super::ui::set_caption(d, splash_win::STATUS, i18n::tr!(i18n::main::INIT_FONTS));
    // no private build: the notice stays hidden
    if let Some(c) = d.find_mut(splash_win::NOT_FOR_DISTRIBUTION) {
        c.visible = false;
    }
    super::images::load_picture(fonts, d, splash_win::IMAGE, "Logo.jpg");
}
