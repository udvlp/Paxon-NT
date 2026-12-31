//! Another core for the running window (the core switcher): connected on a thread of its
//! own while the window goes on with the core it has, then taken in its place. The window
//! leaves the old core (a local core it started ends after its last client and keeps its
//! links) and shows the new one as at a start: its settings, channels, ports, consoles,
//! station database, the input lines written ahead for it and the last connects over it.

#[cfg(not(target_family = "wasm"))]
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use crate::forms::main::id as main_win;
use crate::link::{ConnectError, CoreChoice};
use paxcore::CoreLink;
use widgets::widget::DialogResult;
use widgets::window::Context;

use super::App;

/// A link to a core made beside the window, or why there is none.
pub type Connected = Result<Box<dyn CoreLink + Send>, ConnectError>;

/// Makes the link to a core beside the window ([`super::ui::Host::core_connector`]) and hands it
/// to its argument.
pub type Connector = Box<dyn FnOnce(Box<dyn FnOnce(Connected) + Send>) + Send>;

/// A change of core under way: the choice and where its link comes to.
pub(super) struct Switch {
    choice: CoreChoice,
    result: Arc<Mutex<Option<Connected>>>,
}

/// Connects to the core `choice` names for the settings file `settings`: the core on the other
/// computer, or the local one, running or started now.
#[cfg(not(target_family = "wasm"))]
pub(super) fn connect(choice: &CoreChoice, settings: &Path, wake: paxcore::Waker) -> Connected {
    let link = if choice.remote {
        choice.connect(wake)
    } else {
        let program = crate::link::core_program().ok_or_else(|| {
            let name = if cfg!(windows) { "paxon-core.exe" } else { "paxon-core" };
            format!("{name}: missing")
        })?;
        let service = crate::link::service_settings(settings);
        crate::link::connect_local(&program, settings, service.as_deref(), wake)
    };
    link.map(|l| Box::new(l) as Box<dyn CoreLink + Send>)
}

/// Connects to the core on another computer `choice` names, the only kind a page has; `done` is
/// told.
#[cfg(target_family = "wasm")]
pub(crate) fn begin(
    choice: &CoreChoice,
    wake: paxcore::Waker,
    done: impl FnOnce(Connected) + 'static,
) {
    choice.begin(wake, |link| {
        done(link.map(|l| Box::new(l) as Box<dyn CoreLink + Send>));
    });
}

/// Why a core was not taken, as the user is told: for another protocol version, the versions.
pub(super) fn reason(e: &ConnectError) -> String {
    match e {
        ConnectError::Version { protocol, program, .. } => {
            let theirs = if program.is_empty() {
                i18n::tr!(i18n::main::CORE_PROTOCOL, protocol)
            } else {
                program.clone()
            };
            i18n::tr!(i18n::main::CORE_SWITCH_VERSION, &theirs, crate::version::RELEASE)
        }
        e => e.to_string(),
    }
}

impl App {
    /// The core the window runs on: on another computer, and which.
    pub(super) fn core_now(&self) -> Option<CoreChoice> {
        let remote = self.core.link_state().is_some_and(|l| !l.local);
        let settings = self.config_path.as_deref()?;
        Some(CoreChoice::load(settings)).filter(|c| remote && c.remote)
    }

    /// OK in the core switcher with `choice`: the window goes over to that core unless
    /// it runs on it already (then the choice is only kept).
    pub(super) fn choose_core(&mut self, cx: &mut Context, choice: CoreChoice) {
        let Some(settings) = self.config_path.clone() else { return };
        let remote_now = self.core.link_state().is_some_and(|l| !l.local);
        let same = match self.core_now() {
            Some(now) => choice.remote && choice == now,
            None => !choice.remote && !remote_now,
        };
        if same {
            self.keep_choice(&choice);
            return;
        }
        let connector = self.ui.host.core_connector(&choice, &settings, self.wake.clone());
        let result = Arc::new(Mutex::new(None));
        let (slot, wake) = (result.clone(), self.wake.clone());
        let spawned = portable::work("core switch", move || {
            connector(Box::new(move |connected| {
                *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(connected);
                wake();
            }));
        });
        if let Err(e) = spawned {
            crate::log::error(format_args!("core switch: {e}"));
            return;
        }
        #[cfg(target_family = "wasm")]
        super::page::no_retry();
        // a choice made meanwhile takes the place of the one under way
        self.switching = Some(Switch { choice, result });
        if let Some(main) = cx.find(main_win::FORM)
            && let Some(root) = cx.get(main)
        {
            super::menu_marks::show_core_switching(root);
        }
    }

    /// Writes `choice` for the next start; a failure is logged.
    pub(super) fn keep_choice(&self, choice: &CoreChoice) {
        let Some(settings) = self.config_path.as_deref() else { return };
        if let Err(e) = choice.save(settings) {
            crate::log::error(format_args!("{}: {e}", CoreChoice::path(settings).display()));
        }
    }

    /// With a wake: the core of a change under way, once it is connected, takes the old one's
    /// place; if it could not be reached the window stays with the core it has and says so.
    pub(super) fn core_switch_wake(&mut self, cx: &mut Context) {
        #[cfg(target_family = "wasm")]
        self.page_retry(cx);
        let Some(s) = &self.switching else { return };
        let Some(connected) = s.result.lock().unwrap_or_else(PoisonError::into_inner).take() else {
            return;
        };
        let Some(Switch { choice, .. }) = self.switching.take() else { return };
        match connected {
            Ok(link) => {
                self.keep_choice(&choice);
                self.take_core(cx, link, &choice);
            }
            #[cfg(target_family = "wasm")]
            Err(e) if self.core.link_state().is_none() => self.page_unreached(cx, choice, &e),
            Err(e) => {
                let why = reason(&e);
                crate::log::error(format_args!("core switch: {why}"));
                #[cfg(target_family = "wasm")]
                if let (ConnectError::Version { protocol, .. }, Some(settings)) =
                    (&e, self.config_path.clone())
                {
                    let choice = choice.clone();
                    crate::web::open_version(*protocol, move || drop(choice.save(&settings)));
                }
                // what was typed for another computer is kept while the local core runs
                if choice.remote && self.core_now().is_none() {
                    self.keep_choice(&CoreChoice { remote: false, ..choice });
                }
                // the switcher shows the core it has again
                if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
                    Self::show_link(root, self.link.as_ref());
                    self.show_core_switcher(root);
                }
                self.ui.add_report(i18n::tr!(i18n::main::CORE_SWITCH_FAILED, &why));
                (self.wake)();
            }
        }
    }

    /// `link` in place of the core the window has: what the window knew of the old one goes,
    /// it asks the new one for its state as at a start.
    pub(super) fn take_core(
        &mut self,
        cx: &mut Context,
        link: Box<dyn CoreLink>,
        choice: &CoreChoice,
    ) {
        // what is written ahead stays with the core it was written for
        self.save_input_lines(cx);
        self.store_open_station(cx);
        let old = std::mem::replace(&mut self.core, link);
        // (its events are the old core's)
        drop(old.shutdown(false));
        self.core_ended = false;
        // (the channel it reserved is one of the old core's, which has freed it)
        if let Some((_, d)) = self.dialogs.find_mut::<super::connect_dlg::ConnectDialog>() {
            d.channel = None;
        }
        // the dialogs show the old core's state: they close
        for id in self.dialogs.open.keys().copied().collect::<Vec<_>>() {
            cx.close(id, DialogResult::Cancel);
        }
        self.requests_lost(cx);
        self.own_station_changes.clear();
        self.core_base = None;
        self.core_settings_told = None;
        self.devices_changed = None;
        self.given.clear();
        self.numbers_sent = false;
        self.core_folders = None;
        self.sounds_later.clear();
        self.ui.notes.forget();
        let ports = &mut self.model.ports;
        ports.states.clear();
        ports.radio.clear();
        ports.pings.clear();
        ports.views.clear();
        ports.versions.clear();
        ports.hardware = paxcore::Hardware::default();
        let remote = self.core.link_state().is_some_and(|l| !l.local);
        let place = remote.then(|| choice.place());
        self.inputs =
            self.data.as_deref().map(|d| super::textbuffers::input_folder(d, place.as_deref()));
        self.load_inputs(cx, false);
        self.config.run.history.go_to_core(place.as_deref().unwrap_or_default());
        self.ui.core_updates.choice = Some(choice.clone()).filter(|c| c.remote);
        self.clear_consoles(cx);
        self.heard_clear(cx);
        self.end_recording(cx);
        self.follow_clear(cx);
        self.node_view_clear(cx);
        self.radio_view_clear(cx);
        self.modem_view_clear(cx);
        self.waterfall_clear(cx);
        self.ping_lost(cx);
        self.port_check_lost(cx);
        self.beacons_told(cx, Vec::new());
        // the status bar shows the new core with the next wake
        self.link = None;
        self.request_state();
        (self.wake)();
    }
}
