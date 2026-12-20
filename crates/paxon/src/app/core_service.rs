//! Reachable from other computers › Running without a window, As a service (not in Paxon 3,
//! K-8): the core of this computer set up as a service, so that it runs on without the window, or the service removed again. For this
//! computer (the system service, starting without a login, with administrator rights which
//! the system asks for) it takes over the data of the window's settings (K-9); for the user
//! (starting at the login) it runs with the window's settings. The window's own core ends
//! first; its link waits meanwhile and then finds the service's core by itself.

use std::sync::mpsc::{self, Receiver, Sender};

use i18n::form::main as t;
use i18n::tr;
use paxon_core::service::{self, Scope};
use widgets::widget::DialogResult;
use widgets::window::Context;

use super::App;
use super::ui::Button;
use crate::Forms;

/// What the window asked of `paxon-core`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Job {
    Install(Scope),
    Remove(Scope),
}

/// How it went: what `paxon-core` said, or why not.
struct Done {
    job: Job,
    result: Result<String, String>,
}

/// The job under way and its answer.
pub(super) struct CoreService {
    tx: Sender<Done>,
    rx: Receiver<Done>,
    busy: bool,
    /// The user's service is set up: once the link is on its core, it may start a core of its
    /// own again (when the service is gone some day).
    release: bool,
}

impl Default for CoreService {
    fn default() -> CoreService {
        let (tx, rx) = mpsc::channel();
        CoreService { tx, rx, busy: false, release: false }
    }
}

impl App {
    /// Running without a window, As a service: asks what to set up, or whether to remove the
    /// service there.
    pub(super) fn ask_core_service(&mut self, forms: &Forms, cx: &mut Context) {
        let remote = self.core.link_state().is_some_and(|l| !l.local);
        if self.ui.core_service.busy || remote {
            return;
        }
        let Some(settings) = self.config_path.clone() else { return };
        let answer = |yes: Option<Job>, no: Option<Job>| {
            move |app: &mut App, _: &Forms, _: &mut Context, result| match result {
                DialogResult::Yes => yes.into_iter().for_each(|j| app.run_core_service(j)),
                DialogResult::No => no.into_iter().for_each(|j| app.run_core_service(j)),
                _ => {}
            }
        };
        if service::installed(Scope::System) {
            let data = service::system_data();
            let text = tr!(t::CORE_SERVICE_REMOVE_SYSTEM, data.to_string_lossy());
            let remove = answer(Some(Job::Remove(Scope::System)), None);
            self.ask(forms, cx, "Paxon", &text, &[Button::Yes, Button::No], remove);
        } else if service::installed(Scope::User) {
            let text = t::CORE_SERVICE_REMOVE_USER.text();
            let remove = answer(Some(Job::Remove(Scope::User)), None);
            self.ask(forms, cx, "Paxon", text, &[Button::Yes, Button::No], remove);
        } else if crate::link::service_settings(&settings).is_some() {
            // (the system service takes over the default settings only)
            let text = t::CORE_SERVICE_ASK.text();
            let set_up = answer(Some(Job::Install(Scope::System)), Some(Job::Install(Scope::User)));
            let buttons = [Button::Yes, Button::No, Button::Cancel];
            self.ask(forms, cx, "Paxon", text, &buttons, set_up);
        } else {
            let text = t::CORE_SERVICE_ASK_USER.text();
            let set_up = answer(Some(Job::Install(Scope::User)), None);
            self.ask(forms, cx, "Paxon", text, &[Button::Yes, Button::No], set_up);
        }
    }

    /// Runs `job` on a thread of its own: the window's own core ends first (for a service to
    /// be set up), then `paxon-core` does it, with administrator rights for the system.
    fn run_core_service(&mut self, job: Job) {
        let Some(settings) = self.config_path.clone() else { return };
        let default = crate::link::service_settings(&settings).is_some();
        if let Job::Install(_) = job {
            // the link starts no core of its own meanwhile: it waits for the service's
            self.core.wait_for_service(true);
        }
        let (tx, wake) = (self.ui.core_service.tx.clone(), self.wake.clone());
        let spawned = std::thread::Builder::new().name("core service".into()).spawn(move || {
            let result = (|| {
                let program = crate::link::core_program()
                    .ok_or_else(|| "paxon-core is missing next to this program".to_string())?;
                let file = settings.to_string_lossy().into_owned();
                let (what, scope) = match job {
                    Job::Install(s) => ("--install-service", s),
                    Job::Remove(s) => ("--uninstall-service", s),
                };
                let mut args = vec![what];
                args.push(if scope == Scope::System { "--system" } else { "--user" });
                match job {
                    Job::Install(Scope::System) => {
                        crate::link::end_core(&settings)?;
                        args.extend(["--take-data", &file]);
                    }
                    Job::Install(Scope::User) => {
                        crate::link::end_core(&settings)?;
                        if !default {
                            args.extend(["--config", &file]);
                        }
                    }
                    Job::Remove(_) => {}
                }
                paxon_core::elevate::run_core(&program, &args, scope == Scope::System)
            })();
            let _ = tx.send(Done { job, result });
            wake();
        });
        match spawned {
            Ok(_) => self.ui.core_service.busy = true,
            Err(e) => {
                self.core.wait_for_service(false);
                crate::log::error(format_args!("core service: {e}"));
            }
        }
    }

    /// On every Wake: how the job went, told; the link starts a core of its own again where
    /// there is no service (any more).
    pub(super) fn core_service_wake(&mut self, forms: &Forms, cx: &mut Context) {
        let connected = self.core.link_state().is_some_and(|l| l.connected);
        if self.ui.core_service.release && connected {
            self.ui.core_service.release = false;
            self.core.wait_for_service(false);
        }
        while let Ok(done) = self.ui.core_service.rx.try_recv() {
            self.ui.core_service.busy = false;
            match (done.job, done.result.is_ok()) {
                // (the link stays on the system service's core)
                (Job::Install(Scope::System), true) => {}
                (Job::Install(Scope::User), true) => self.ui.core_service.release = true,
                _ => self.core.wait_for_service(false),
            }
            let text = match &done.result {
                Ok(said) => tr!(t::CORE_SERVICE_DONE, said),
                Err(e) => {
                    crate::log::error(format_args!("core service: {e}"));
                    tr!(t::CORE_SERVICE_FAILED, e)
                }
            };
            self.ask(forms, cx, "Paxon", &text, &[Button::Ok], super::actions::no_answer);
        }
    }
}
