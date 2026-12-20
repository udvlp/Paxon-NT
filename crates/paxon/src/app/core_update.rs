//! The core on another computer brought to this program's version (not in Paxon 3): a core
//! older than the window is offered an update, at the start when it speaks another protocol
//! version (the window then runs on the local core), once per version when the window is
//! connected to it, and in the core switcher, Update. Yes sends the update request
//! (`CoreChoice::request_update`, `paxon_core::upgrade`) in another thread; the answer is told.

use std::sync::mpsc::{self, Receiver, Sender};

use crate::link::{CoreChoice, UpdateRequestError};
use i18n::tr;
use i18n::update as t;
use proto::upgrade::{self, Answer, Reason};
use widgets::widget::DialogResult;
use widgets::window::Context;

use super::App;
use super::ui::Button;
use crate::Forms;

/// The answer of the core, for the version asked for.
struct Answered {
    version: String,
    at_start: bool,
    result: Result<(Answer, String), UpdateRequestError>,
}

pub(super) struct CoreUpdates {
    tx: Sender<Answered>,
    rx: Receiver<Answered>,
    /// The core's version to offer an update for once no other message is open, and whether
    /// at the start (the window runs on the local core).
    offer: Option<(String, bool)>,
    /// The core versions offered while connected (each once).
    offered: Vec<String>,
    /// A request is under way.
    asking: bool,
    /// The core on another computer as the core switcher named it at the start: the
    /// one the window was connected to or offered (a change there counts from the next
    /// start, CC-39).
    pub(super) choice: Option<CoreChoice>,
}

impl Default for CoreUpdates {
    fn default() -> CoreUpdates {
        let (tx, rx) = mpsc::channel();
        CoreUpdates { tx, rx, offer: None, offered: Vec::new(), asking: false, choice: None }
    }
}

impl CoreUpdates {
    /// An offer waits for the open message boxes to close.
    pub(super) fn waiting(&self) -> bool {
        self.offer.is_some()
    }
}

/// Whether a core of version `core` is older than this program.
pub(super) fn older(core: &str) -> bool {
    update::newer(&update::current_version(), core).is_some()
}

/// Why the core cannot update itself, in the window's language; a reason of a newer core that
/// this window does not know as it came.
fn reason(why: &str) -> String {
    match Reason::of(why) {
        Some(Reason::NotAService) => tr!(t::CORE_UPDATE_WHY_SERVICE).to_string(),
        Some(Reason::PackagesOnlyAsService) => tr!(t::CORE_UPDATE_WHY_PACKAGES).to_string(),
        Some(Reason::HelperMissing) => tr!(t::CORE_UPDATE_WHY_HELPER).to_string(),
        Some(Reason::ByHand) => tr!(t::CORE_UPDATE_WHY_BY_HAND).to_string(),
        None => why.to_string(),
    }
}

/// "4.0.4034", or "an older version" where the core did not tell its version.
fn named(version: &str) -> String {
    if version.is_empty() { tr!(t::CORE_UNKNOWN).to_string() } else { version.to_string() }
}

impl App {
    /// The short name of the core on another computer an update is for: the one chosen at the
    /// start, else the one the window works with.
    fn update_target(&self) -> String {
        let chosen = self.ui.core_updates.choice.as_ref().map(|c| self.favorites().label_of(c));
        chosen.or_else(|| self.remote_core_name()).unwrap_or_default()
    }

    /// Offers to update the core on another computer, of version `core` (empty: not told),
    /// once no other message is open: `at_start`, the window runs on the local core, as the
    /// other one speaks an older protocol; else it is connected to it (once per version).
    pub(super) fn offer_core_update(&mut self, core: String, at_start: bool) {
        let u = &mut self.ui.core_updates;
        if !at_start {
            if u.offered.contains(&core) {
                return;
            }
            u.offered.push(core.clone());
        }
        u.offer = Some((core, at_start));
        (self.wake)();
    }

    /// At the start: the core on another computer, of version `core`, speaks an older
    /// protocol; the window runs on the local core. Offered once the main window runs.
    pub fn offer_core_update_at_start(&mut self, core: String) {
        self.offer_core_update(core, true);
    }

    /// The link to a core on another computer: an older one is offered an update (once per
    /// version) and the core switcher, Update is enabled for it.
    pub(super) fn core_update_link(&mut self) -> bool {
        let older_core = self
            .link
            .as_ref()
            .filter(|l| !l.local && l.connected && !l.program.is_empty() && older(&l.program))
            .map(|l| l.program.clone());
        if let Some(core) = &older_core {
            self.offer_core_update(core.clone(), false);
        }
        older_core.is_some()
    }

    /// The core switcher, Update: asks again, whatever was answered before.
    pub(super) fn ask_core_update(&mut self, forms: &Forms, cx: &mut Context) {
        let Some(core) = self.link.as_ref().filter(|l| !l.local).map(|l| l.program.clone()) else {
            return;
        };
        self.ask_core(forms, cx, core, false);
    }

    /// On every Wake: the answers of the cores asked.
    pub(super) fn core_updates_wake(&mut self, forms: &Forms, cx: &mut Context) {
        while let Ok(a) = self.ui.core_updates.rx.try_recv() {
            self.ui.core_updates.asking = false;
            let name = self.update_target();
            let theirs = &a.version;
            let text = match a.result {
                Ok((Answer::Started, _)) if a.at_start => {
                    tr!(t::CORE_UPDATE_STARTED_RESTART, &name, theirs)
                }
                Ok((Answer::Started, _)) => tr!(t::CORE_UPDATE_STARTED, &name, theirs),
                Ok((Answer::NotNewer, why)) => {
                    let runs = upgrade::running(&why).map_or(why.clone(), named);
                    tr!(t::CORE_UPDATE_NOT_NEWER, &name, &runs)
                }
                Ok((Answer::NoWay, why)) => tr!(t::CORE_UPDATE_NO_WAY, &name, &reason(&why)),
                Ok((Answer::Failed, why)) => tr!(t::CORE_UPDATE_FAILED, &name, &why),
                Err(UpdateRequestError::TooOld) => tr!(t::CORE_UPDATE_TOO_OLD, &name).to_string(),
                Err(UpdateRequestError::Failed(e)) => tr!(t::CORE_UPDATE_UNREACHABLE, &name, &e),
            };
            self.ask(forms, cx, "Paxon", &text, &[Button::Ok], super::actions::no_answer);
        }
    }

    /// After the messages of the Wake: the offer waiting, once no other message is open.
    pub(super) fn core_updates_ask(&mut self, forms: &Forms, cx: &mut Context) {
        if self.questions_open() || self.ui.core_updates.asking {
            return;
        }
        if let Some((core, at_start)) = self.ui.core_updates.offer.take() {
            self.ask_core(forms, cx, core, at_start);
        }
    }

    fn ask_core(&mut self, forms: &Forms, cx: &mut Context, core: String, at_start: bool) {
        let mine = update::current_version();
        let name = self.update_target();
        let text = if at_start {
            tr!(t::CORE_OLDER_ASK, &name, &named(&core), &mine)
        } else {
            tr!(t::CORE_UPDATE_ASK, &name, &named(&core), &mine)
        };
        let answer = move |app: &mut App, _: &Forms, _: &mut Context, result| {
            if result == DialogResult::Yes {
                app.request_core_update(at_start);
            }
        };
        self.ask(forms, cx, "Paxon", &text, &[Button::Yes, Button::No], answer);
    }

    /// Sends the update request to the core chosen in the core switcher at the start.
    fn request_core_update(&mut self, at_start: bool) {
        let u = &mut self.ui.core_updates;
        if u.asking {
            return;
        }
        u.asking = true;
        let (tx, wake) = (u.tx.clone(), self.wake.clone());
        let version = update::current_version();
        let choice = u.choice.clone();
        let spawned = std::thread::Builder::new().name("core update".into()).spawn(move || {
            let result = match choice {
                Some(c) => c.request_update(&version),
                None => Err(UpdateRequestError::Failed("no core on another computer".into())),
            };
            let _ = tx.send(Answered { version, at_start, result });
            wake();
        });
        if spawned.is_err() {
            self.ui.core_updates.asking = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reasons of a core are worded in the window's language; one it does not know stays.
    #[test]
    fn the_reasons_are_worded_here() {
        let why = Reason::NotAService.text();
        assert!(!reason(why).is_empty() && reason(why) != why);
        assert_eq!(reason("disk full"), "disk full");
    }

    #[test]
    fn only_an_older_core_is_offered() {
        assert!(older("4.0.1"));
        assert!(!older(&update::current_version()));
        assert!(!older("99.0.1"));
        assert!(!older(""));
    }
}
