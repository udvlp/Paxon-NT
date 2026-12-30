//! The window in a page before it has a core, which is always one on another computer: it asks for
//! an access, or tries the core of the last time until that is reached.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use paxcore::{Command, CoreLink, Event};
use portable::time::Instant;
use widgets::window::Context;

use super::App;
use super::core_switch::reason;
use crate::Forms;
use crate::forms::main::id as main_win;
use crate::link::{ConnectError, CoreChoice, default_label};

/// The pause between two tries of a core not reached.
const AGAIN: Duration = Duration::from_secs(5);

thread_local! {
    /// The core to be tried again, and when.
    static RETRY: RefCell<Option<(CoreChoice, Instant)>> = const { RefCell::new(None) };
    /// The core not reached that the user has been told of.
    static TOLD: RefCell<Option<CoreChoice>> = const { RefCell::new(None) };
    /// The page has begun ([`App::page_wake`]).
    static BEGUN: Cell<bool> = const { Cell::new(false) };
    /// A recording or a log runs, whose file goes to the browser's downloads at its end only.
    static WRITES: Cell<bool> = const { Cell::new(false) };
}

/// Takes the menu items out of the main window `root` that a page has no use for.
pub fn page_items(root: &mut widgets::Control) {
    const NOT_HERE: [&str; 5] = [
        main_win::EXIT,
        main_win::BACKUP,
        main_win::CHECK_UPDATES,
        main_win::CORE_UPDATE,
        main_win::CORE_STOP,
    ];
    root.for_each_item_mut(&mut |i| {
        if i.action.as_deref().is_some_and(|a| NOT_HERE.contains(&a)) {
            i.visible = false;
        }
    });
}

/// Takes out of the settings dialog what a page has no use for: it is always the newest version.
pub(super) fn page_settings(root: &mut widgets::Control) {
    crate::controls::set_visible(root, crate::forms::extended::id::UPDATE_GROUP, false);
}

/// Whether the user would lose a file if the page went now.
pub fn page_writes() -> bool {
    WRITES.get()
}

/// In place of a core until the page is connected with one.
pub struct NoCore;

impl CoreLink for NoCore {
    fn send(&self, _: Command) -> bool {
        false
    }

    fn take_events(&self) -> Vec<Event> {
        Vec::new()
    }

    fn shutdown(self: Box<Self>, _: bool) -> Vec<Event> {
        Vec::new()
    }
}

/// Another core is tried now.
pub(super) fn no_retry() {
    RETRY.set(None);
}

impl App {
    /// The sound file `chosen` in the browser, copied into the folder of the sounds `to`, where
    /// it is still there the next time; a big one is not: the browser keeps about 5 MB for all.
    pub(super) fn page_sound(&mut self, chosen: PathBuf, to: &Path) -> PathBuf {
        const MOST: usize = 1_000_000;
        let name = chosen.file_name().unwrap_or_default().to_os_string();
        let kept = to.join(&name);
        let data = portable::fs::read(&chosen).ok().filter(|d| d.len() <= MOST);
        if data.is_some_and(|d| portable::fs::write(&kept, d).is_ok()) {
            return kept;
        }
        let name = name.to_string_lossy().into_owned();
        self.ui.add_report(i18n::tr!(i18n::sounds::PAGE_BIG_FILE, &name));
        (self.wake)();
        chosen
    }

    /// Says which files the sound scheme names that the page does not have: the browser gives it
    /// the scheme alone.
    pub(super) fn page_scheme(&mut self, scheme: &BTreeMap<u8, crate::sound_scheme::SchemeSound>) {
        let folder = self.folders().sounds;
        let name = |s: &str| s.rsplit(['\\', '/']).next().unwrap_or(s).to_string();
        let missing: BTreeSet<String> = scheme
            .values()
            .filter(|s| s.signal == config::Signal::Wave && !s.wav_file.is_empty())
            .filter(|s| !portable::fs::is_there(&s.wav_file))
            .map(|s| name(&s.wav_file))
            .filter(|n| !portable::fs::is_there(folder.join(n)))
            .collect();
        if !missing.is_empty() {
            let names = missing.into_iter().collect::<Vec<_>>().join(", ");
            self.ui.add_report(i18n::tr!(i18n::sounds::PAGE_SCHEME_FILES, &names));
            (self.wake)();
        }
    }

    /// The dialog that asks for an access was closed without one: a page that has no core tries
    /// the one of the last time.
    pub(super) fn page_declined(&mut self, cx: &mut Context) {
        let Some(settings) = self.config_path.clone() else { return };
        let last = CoreChoice::load(&settings);
        if self.core.link_state().is_none() && self.switching.is_none() && last.remote {
            self.choose_core(cx, last);
        }
    }

    /// With a wake, once the main window is there: `access`, the access line of the page's
    /// address, is offered to be added; without one the core of the last time is taken; without
    /// either an access is asked for.
    pub fn page_wake(&mut self, forms: &Forms, cx: &mut Context, access: fn() -> Option<String>) {
        if BEGUN.replace(true) {
            return;
        }
        let access = access();
        if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            Self::show_link(root, None);
            self.show_core_switcher(root);
        }
        let Some(settings) = self.config_path.clone() else { return };
        let last = CoreChoice::load(&settings);
        if access.is_none() && last.remote {
            self.choose_core(cx, last);
        } else {
            self.add_core(forms, cx, access);
        }
    }

    /// The core `choice` names was not reached while the page has none: said once, tried again
    /// but for a key it does not know; one of another version has a page of its own.
    pub(super) fn page_unreached(
        &mut self,
        cx: &mut Context,
        choice: CoreChoice,
        e: &ConnectError,
    ) {
        crate::log::error(format_args!("core: {e}"));
        if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            Self::show_link(root, None);
            self.show_core_switcher(root);
        }
        if let ConnectError::Version { protocol, .. } = e {
            self.keep_choice(&choice);
            crate::web::open_version(*protocol, || {});
        }
        let favorites = self.favorites();
        let name = favorites
            .position(&choice)
            .map_or_else(|| default_label(&choice, ""), |i| favorites.cores[i].label.clone());
        let again = TOLD.replace(Some(choice.clone())).as_ref() == Some(&choice);
        let text = match e {
            ConnectError::UnknownKey { .. } | ConnectError::Version { .. } => {
                i18n::tr!(i18n::main::CORE_SWITCH_FAILED, &reason(e))
            }
            e => {
                RETRY.set(Some((choice, Instant::now() + AGAIN)));
                let wake = self.wake.clone();
                portable::after(AGAIN + Duration::from_millis(20), move || wake());
                if again {
                    return;
                }
                i18n::tr!(i18n::main::CORE_PAGE_UNREACHED, &name, &reason(e))
            }
        };
        self.ui.add_report(text);
        (self.wake)();
    }

    /// With a wake: the core not reached is tried again once it is time.
    pub(super) fn page_retry(&mut self, cx: &mut Context) {
        let due = RETRY.with_borrow_mut(|r| r.take_if(|(_, at)| Instant::now() >= *at));
        if let Some((choice, _)) = due {
            self.choose_core(cx, choice);
        }
    }

    /// After every event (nobody tells before a page goes): how the main window is divided and
    /// the channel shown, for the next time.
    pub fn page_state(&mut self, cx: &mut Context) {
        if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            super::main_window::store_panels(root, &mut self.config.run.windows.main);
        }
        self.config.run.windows.main.channel = Some(self.model.active as u32);
        let logs = (1..=self.model.channel_count())
            .any(|n| self.model.channel_ui(n).is_some_and(|c| c.log.is_some()));
        WRITES.set(logs || self.ui.recording.is_some());
    }

    /// The page is seen again, or the network is back: a connection lost is tried at once.
    pub fn page_back(&mut self) {
        self.core.try_now();
        RETRY.with_borrow_mut(|r| {
            if let Some((_, at)) = r {
                *at = Instant::now();
            }
        });
        (self.wake)();
    }
}
