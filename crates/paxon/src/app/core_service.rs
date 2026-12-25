//! Reachable from other computers › Running without a window (not in Paxon 3, K-8, V9): how
//! Paxon runs on this computer, chosen there ([`Running`]); for a service of its own the core
//! of this computer is set up as one, so that it runs on without the window, and the service
//! removed again when another way is chosen. For this
//! computer (the system service, starting without a login, with administrator rights which
//! the system asks for) it takes over the data of the window's settings (K-9); for the user
//! (starting at the login) it runs with the window's settings. The window's own core ends
//! first; its link waits meanwhile and then finds the service's core by itself.

use std::sync::mpsc::{self, Receiver, Sender};

use i18n::form::main as t;
use i18n::tr;
use paxon_system::service::{self, Scope};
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

/// How Paxon runs on this computer: the choice of Running without a window (V9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Running {
    /// Only while a window is open.
    Window,
    /// On after the last window, until the logout (`general.core_keep_running`).
    Background,
    /// The user's service, from the login.
    User,
    /// The computer's service, from its start.
    System,
}

impl Running {
    /// As it is set up on this computer: a service, else the setting `keep_running`.
    pub(super) fn here(keep_running: bool) -> Running {
        if service::installed(Scope::System) {
            Running::System
        } else if service::installed(Scope::User) {
            Running::User
        } else {
            Running::without_service(keep_running)
        }
    }

    /// Without a service: on after the window or not.
    pub(super) fn without_service(keep_running: bool) -> Running {
        if keep_running { Running::Background } else { Running::Window }
    }

    /// The service this way is, if it is one.
    pub(super) fn scope(self) -> Option<Scope> {
        match self {
            Running::Window | Running::Background => None,
            Running::User => Some(Scope::User),
            Running::System => Some(Scope::System),
        }
    }
}

/// What turns the way `from` into `to`: the service of `from` removed, the one of `to` set up.
fn jobs(from: Running, to: Running) -> Vec<Job> {
    if from.scope() == to.scope() {
        return Vec::new();
    }
    from.scope().map(Job::Remove).into_iter().chain(to.scope().map(Job::Install)).collect()
}

impl App {
    /// Paxon is to run as `to` instead of `from`, on this computer: the services that takes
    /// are removed and set up (on a thread of their own; the system asks for administrator
    /// rights), and the window tells how it went.
    pub(super) fn change_running(&mut self, from: Running, to: Running) {
        let remote = self.core.link_state().is_some_and(|l| !l.local);
        let jobs = jobs(from, to);
        if jobs.is_empty() || self.ui.core_service.busy || remote {
            return;
        }
        self.run_core_jobs(jobs);
    }

    /// Runs `jobs` one after the other on a thread of its own, up to the first that fails: the
    /// window's own core ends first (for a service to be set up), then `paxon-core` does it,
    /// with administrator rights for the system.
    fn run_core_jobs(&mut self, jobs: Vec<Job>) {
        let Some(settings) = self.config_path.clone() else { return };
        let default = crate::link::service_settings(&settings).is_some();
        if jobs.iter().any(|j| matches!(j, Job::Install(_))) {
            // the link starts no core of its own meanwhile: it waits for the service's
            self.core.wait_for_service(true);
        }
        let (tx, wake) = (self.ui.core_service.tx.clone(), self.wake.clone());
        let spawned = std::thread::Builder::new().name("core service".into()).spawn(move || {
            let one = |job: Job| {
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
                paxon_system::elevate::run_core(&program, &args, scope == Scope::System)
            };
            let mut said = Vec::new();
            let mut done = None;
            for job in jobs {
                match one(job) {
                    Ok(s) => said.push(s),
                    Err(e) => {
                        done = Some(Done { job, result: Err(e) });
                        break;
                    }
                }
                done = Some(Done { job, result: Ok(said.join("\n")) });
            }
            if let Some(done) = done {
                let _ = tx.send(done);
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A change of the way removes the service there and sets up the one wanted, nothing else.
    #[test]
    fn the_jobs_between_two_ways() {
        use Running::*;
        assert!(jobs(Window, Background).is_empty());
        assert!(jobs(System, System).is_empty());
        assert_eq!(jobs(Window, User), [Job::Install(Scope::User)]);
        assert_eq!(jobs(Background, System), [Job::Install(Scope::System)]);
        assert_eq!(jobs(System, Window), [Job::Remove(Scope::System)]);
        assert_eq!(jobs(User, Background), [Job::Remove(Scope::User)]);
        assert_eq!(jobs(System, User), [Job::Remove(Scope::System), Job::Install(Scope::User)]);
        assert_eq!(Running::without_service(true), Background);
        assert_eq!(Running::without_service(false), Window);
    }
}
