//! The core on another computer brought to this program's version (not in Paxon 3): a core
//! older than the window shows as a button with the window's version left of the core switcher
//! (`main_win::UPDATE_BUTTON`, `updates.rs`), and the core switcher has Update (one that speaks
//! another protocol version is asked about at the start, `window.rs`). A click on the button, or
//! Yes to the question of Update, sends the update request
//! (`CoreChoice::request_update`, `paxon_system::upgrade`) in another thread. Once the core
//! installs, the button is grey and its hint says so, until the core ends for it; any other
//! answer is told ([`answer_text`]).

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
    result: Result<(Answer, String), UpdateRequestError>,
}

pub(super) struct CoreUpdates {
    tx: Sender<Answered>,
    rx: Receiver<Answered>,
    /// A request is under way.
    asking: bool,
    /// What the core said it installs now, for the button's hint; until the link changes.
    pub(super) installing: Option<String>,
    /// The core on another computer as the core switcher named it at the start: the
    /// one the window was connected to or offered (a change there counts from the next
    /// start, CC-39).
    pub(super) choice: Option<CoreChoice>,
}

impl Default for CoreUpdates {
    fn default() -> CoreUpdates {
        let (tx, rx) = mpsc::channel();
        CoreUpdates { tx, rx, asking: false, installing: None, choice: None }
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

/// The answer of the core `name` asked to install `version`, worded.
pub(crate) fn answer_text(
    name: &str,
    version: &str,
    result: &Result<(Answer, String), UpdateRequestError>,
) -> String {
    match result {
        Ok((Answer::Started, _)) => tr!(t::CORE_UPDATE_STARTED, name, version),
        Ok((Answer::NotNewer, why)) => {
            let runs = upgrade::running(why).map_or(why.clone(), named);
            tr!(t::CORE_UPDATE_NOT_NEWER, name, &runs)
        }
        Ok((Answer::NoWay, why)) => tr!(t::CORE_UPDATE_NO_WAY, name, &reason(why)),
        Ok((Answer::Failed, why)) => tr!(t::CORE_UPDATE_FAILED, name, why),
        Err(UpdateRequestError::TooOld) => tr!(t::CORE_UPDATE_TOO_OLD, name).to_string(),
        Err(UpdateRequestError::Failed(e)) => tr!(t::CORE_UPDATE_UNREACHABLE, name, e),
    }
}

/// "4.0.4034", or "an older version" where the core did not tell its version.
fn named(version: &str) -> String {
    if version.is_empty() { tr!(t::CORE_UNKNOWN).to_string() } else { version.to_string() }
}

impl App {
    /// The short name of the core on another computer an update is for: the one chosen at the
    /// start, else the one the window works with.
    pub(super) fn update_target(&self) -> String {
        let chosen = self.ui.core_updates.choice.as_ref().map(|c| self.favorites().label_of(c));
        chosen.or_else(|| self.remote_core_name()).unwrap_or_default()
    }

    /// The version of the core on another computer the window is connected to, if that is
    /// older than the window.
    pub(super) fn older_core(&self) -> Option<String> {
        // (a page cannot ask it to)
        if cfg!(target_family = "wasm") {
            return None;
        }
        let link = self.link.as_ref().filter(|l| !l.local && l.connected)?;
        older(&link.program).then(|| link.program.clone())
    }

    /// The core switcher, Update: asks whether to.
    pub(super) fn ask_core_update(&mut self, forms: &Forms, cx: &mut Context) {
        let Some(core) = self.link.as_ref().filter(|l| !l.local).map(|l| l.program.clone()) else {
            return;
        };
        self.ask_core(forms, cx, core);
    }

    /// On every Wake: the answers of the cores asked.
    pub(super) fn core_updates_wake(&mut self, forms: &Forms, cx: &mut Context) {
        while let Ok(a) = self.ui.core_updates.rx.try_recv() {
            self.ui.core_updates.asking = false;
            let text = answer_text(&self.update_target(), &a.version, &a.result);
            if matches!(a.result, Ok((Answer::Started, _))) {
                self.ui.core_updates.installing = Some(text);
                self.show_update(cx);
                continue;
            }
            self.ask(forms, cx, "Paxon", &text, &[Button::Ok], super::actions::no_answer);
        }
    }

    fn ask_core(&mut self, forms: &Forms, cx: &mut Context, core: String) {
        let mine = update::current_version();
        let name = self.update_target();
        let text = tr!(t::CORE_UPDATE_ASK, &name, &named(&core), &mine);
        let answer = move |app: &mut App, _: &Forms, _: &mut Context, result| {
            if result == DialogResult::Yes {
                app.request_core_update();
            }
        };
        self.ask(forms, cx, "Paxon", &text, &[Button::Yes, Button::No], answer);
    }

    /// Sends the update request to the core chosen in the core switcher at the start.
    pub(super) fn request_core_update(&mut self) {
        let u = &mut self.ui.core_updates;
        if u.asking {
            return;
        }
        u.asking = true;
        let (tx, wake) = (u.tx.clone(), self.wake.clone());
        let version = update::current_version();
        let choice = u.choice.clone();
        let spawned = portable::work("core update", move || {
            let result = match choice {
                #[cfg(not(target_family = "wasm"))]
                Some(c) => c.request_update(&version),
                #[cfg(target_family = "wasm")]
                Some(_) => Err(UpdateRequestError::Failed("not from a page".into())),
                None => Err(UpdateRequestError::Failed("no core on another computer".into())),
            };
            let _ = tx.send(Answered { version, result });
            wake();
        });
        if spawned.is_err() {
            self.ui.core_updates.asking = false;
        }
    }
}

#[cfg(test)]
impl CoreUpdates {
    /// The core answered that it installs `version` (the tests).
    pub(super) fn started(&self, version: &str) {
        let result = Ok((Answer::Started, String::new()));
        let _ = self.tx.send(Answered { version: version.into(), result });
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
