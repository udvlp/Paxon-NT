//! The band over the consoles while the connection to the core on another computer is lost
//! (not in Paxon 3): after a moment (short breaks the link mends itself pass unseen) it says
//! since when and offers to try again now or to work on this computer; a key the other
//! computer refuses offers to enter a new access instead. Lines sent meanwhile do not go: the
//! band counts them, and says so once the connection is back until it is closed or the next
//! line goes.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use widgets::Control;
use widgets::window::Context;

use super::App;
use super::ui;
use crate::Forms;
use crate::forms::main::id as main_win;
use i18n::main as t;

/// How long the connection is away before the band shows (unless a line was not sent).
pub(super) const SHOWN_AFTER: Duration = Duration::from_secs(3);

/// The space between the band's buttons, and at its right edge.
const GAP: i32 = 6;

#[derive(Default)]
pub(super) struct LinkBand {
    /// The connection to the core on another computer lost since then.
    pub(super) lost: Option<Instant>,
    /// The lines that did not go since it was lost (or before the band was closed).
    pub(super) unsent: usize,
    /// The connection is back with lines not sent: the band says so until it is closed.
    back: bool,
    /// Ends the thread that wakes the window once a second while the connection is lost.
    ticker: Option<Arc<AtomicBool>>,
}

impl Drop for LinkBand {
    fn drop(&mut self) {
        if let Some(stop) = self.ticker.take() {
            stop.store(true, Ordering::SeqCst);
        }
    }
}

/// How long since `lost`: "0:42", "1:02:03".
fn since(lost: Instant, now: Instant) -> String {
    let s = now.saturating_duration_since(lost).as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// What the band says of `unsent` lines not sent (nothing for none).
fn unsent_text(unsent: usize) -> String {
    match unsent {
        0 => String::new(),
        1 => format!(" {}", t::LINK_BAND_UNSENT_ONE.text()),
        n => format!(" {}", i18n::tr!(t::LINK_BAND_UNSENT, n)),
    }
}

impl App {
    /// The link to the core changed (`link_changed`): lost, the time runs; back, the band
    /// goes (or says what was not sent).
    pub(super) fn link_band_changed(&mut self, cx: &mut Context) {
        let remote = self.link.as_ref().filter(|l| !l.local);
        let down = remote.is_some_and(|l| !l.connected);
        let b = &mut self.ui.link_band;
        match (down, b.lost) {
            (true, None) => {
                b.lost = Some(Instant::now());
                b.back = false;
                let stop = Arc::new(AtomicBool::new(false));
                let (wake, flag) = (self.wake.clone(), stop.clone());
                let ticks = move || {
                    while !flag.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_secs(1));
                        wake();
                    }
                };
                if std::thread::Builder::new().name("link band".into()).spawn(ticks).is_ok() {
                    b.ticker = Some(stop);
                }
            }
            (false, Some(_)) => {
                b.lost = None;
                if let Some(stop) = b.ticker.take() {
                    stop.store(true, Ordering::SeqCst);
                }
                // another core chosen meanwhile: nothing to say of the one before
                b.back = remote.is_some() && b.unsent > 0;
                if !b.back {
                    b.unsent = 0;
                }
            }
            _ => {}
        }
        self.show_link_band(cx);
    }

    /// A line typed into a channel did not go (`sent` false): counted for the band. One that
    /// went with the connection back: what was not sent has been seen to, the band goes.
    pub(super) fn link_band_sent(&mut self, cx: &mut Context, sent: bool) {
        let b = &mut self.ui.link_band;
        if sent && b.back {
            b.back = false;
            b.unsent = 0;
            self.show_link_band(cx);
        } else if !sent && self.link.as_ref().is_some_and(|l| !l.local) {
            b.unsent += 1;
            self.show_link_band(cx);
        }
    }

    /// The band as it stands now (each Wake: the time).
    pub(super) fn show_link_band(&mut self, cx: &mut Context) {
        let Some(main) = cx.find(main_win::FORM) else { return };
        let name = self.remote_core_name().unwrap_or_default();
        let refused = self.link.as_ref().is_some_and(|l| !l.local && l.refused);
        let b = &self.ui.link_band;
        let now = Instant::now();
        let shown = match b.lost {
            Some(lost) => b.unsent > 0 || now.saturating_duration_since(lost) >= SHOWN_AFTER,
            None => b.back,
        };
        let (text, first, here) = match b.lost {
            _ if !shown => (String::new(), "", false),
            Some(_) if refused => (
                i18n::tr!(t::LINK_BAND_REFUSED, &name) + &unsent_text(b.unsent),
                t::LINK_BAND_NEW_ACCESS.text(),
                true,
            ),
            Some(lost) => (
                i18n::tr!(t::LINK_BAND_LOST, &name, &since(lost, now)) + &unsent_text(b.unsent),
                i18n::form::main::LINK_BAND_RETRY.text(),
                true,
            ),
            None => (
                i18n::tr!(t::LINK_BAND_BACK, &name) + &unsent_text(b.unsent),
                t::LINK_BAND_CLOSE.text(),
                false,
            ),
        };
        let face = cx.fonts().dialog(false);
        let fonts = cx.fonts();
        let Some(root) = cx.get(main) else { return };
        let was = root.find(main_win::LINK_BAND).is_some_and(|c| c.visible);
        let said = crate::controls::caption(root, main_win::LINK_BAND_TEXT).unwrap_or_default();
        if was == shown && said == text {
            return;
        }
        ui::set_caption(root, main_win::LINK_BAND_TEXT, &text);
        ui::set_caption(root, main_win::LINK_BAND_RETRY, first);
        crate::controls::set_visible(root, main_win::LINK_BAND_HERE, here);
        crate::controls::set_visible(root, main_win::LINK_BAND, shown);
        if was != shown {
            root.layout(fonts);
        }
        let buttons = [main_win::LINK_BAND_HERE, main_win::LINK_BAND_RETRY];
        place_buttons(root, main_win::LINK_BAND, &[main_win::LINK_BAND_TEXT], &buttons, 90, &face);
    }

    /// A button of the band (`name`); false for any other control.
    pub(super) fn link_band_click(&mut self, forms: &Forms, cx: &mut Context, name: &str) -> bool {
        let b = &mut self.ui.link_band;
        match name {
            main_win::LINK_BAND_RETRY if b.lost.is_none() => {
                // Close: what was not sent has been said
                b.back = false;
                b.unsent = 0;
                self.show_link_band(cx);
            }
            main_win::LINK_BAND_RETRY if self.link.as_ref().is_some_and(|l| l.refused) => {
                self.open_core_connection(forms, cx);
            }
            main_win::LINK_BAND_RETRY => self.core.try_now(),
            main_win::LINK_BAND_HERE => {
                self.core_switcher_click(cx, main_win::CORE_LOCAL_ITEM);
            }
            _ => return false,
        }
        true
    }
}

/// The `buttons` of the band `band`, the last one first, as wide as their captions (`least` at
/// least), from its right edge; the `texts` take the rest. (While it was hidden it did not
/// follow the window's width.)
pub(super) fn place_buttons(
    root: &mut Control,
    band: &str,
    texts: &[&str],
    buttons: &[&str],
    least: i32,
    face: &widgets::font::Face,
) {
    let Some(band) = root.find_mut(band) else { return };
    let mut right = band.rect.w - GAP;
    for name in buttons {
        let Some(c) = band.find_mut(name).filter(|c| c.visible) else { continue };
        let w = (widgets::theme::caption_width(c.caption(), face) + 24).max(least);
        c.rect.x = right - w;
        c.rect.w = w;
        right = c.rect.x - GAP;
    }
    for name in texts {
        if let Some(l) = band.find_mut(name) {
            l.rect.w = (right - GAP - l.rect.x).max(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_since_reads_as_minutes_or_hours() {
        let t = Instant::now();
        assert_eq!(since(t, t + Duration::from_secs(42)), "0:42");
        assert_eq!(since(t, t + Duration::from_secs(62)), "1:02");
        assert_eq!(since(t, t + Duration::from_secs(3723)), "1:02:03");
        assert_eq!(since(t + Duration::from_secs(5), t), "0:00");
    }
}
