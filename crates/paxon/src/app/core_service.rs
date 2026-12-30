//! Reachable from other computers › Running without a window (not in Paxon 3, K-8, V9): how
//! Paxon runs on this computer, chosen there ([`Running`]); for a service of its own the core
//! of this computer is set up as one, so that it runs on without the window, and the service
//! removed again when another way is chosen. For this
//! computer (the system service, starting without a login, with administrator rights which
//! the system asks for) it takes over the data of the window's settings (K-9); for the user
//! (starting at the login) it runs with the window's settings. The window's own core ends
//! first; its link waits meanwhile and then finds the service's core by itself. A service of
//! the computer that was set up before has data of its own: the window asks whether it is to go
//! on with them.

use std::sync::mpsc::{self, Receiver, Sender};

use i18n::form::main as t;
use i18n::tr;
use paxon_system::service::{self, Scope};
use paxon_system::takeover;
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

/// The data the computer's service is set up with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Data {
    /// Those of the window's settings, if it has none of its own.
    Take,
    /// Those of the window's settings; its own are kept beside.
    Replace,
    /// Its own.
    Keep,
}

/// How it went: what `paxon-core` said, or why not.
struct Done {
    job: Job,
    result: Result<String, String>,
    /// The jobs to be done yet, the one that failed first.
    left: Vec<Job>,
    /// The jobs done before.
    done: Vec<Job>,
}

impl Done {
    /// Whether the computer's service was not set up as it has data already.
    fn has_data(&self) -> bool {
        self.job == Job::Install(Scope::System)
            && self.result.as_ref().is_err_and(|e| e.contains(takeover::THERE))
    }
}

/// The arguments for `paxon-core` that do `job`, for the settings `file`; `default`: they are
/// those the user's service takes by itself.
#[cfg(not(target_family = "wasm"))]
fn arguments(job: Job, data: Data, file: &str, default: bool) -> Vec<&str> {
    let (what, scope) = match job {
        Job::Install(s) => ("--install-service", s),
        Job::Remove(s) => ("--uninstall-service", s),
    };
    let mut args = vec![what, if scope == Scope::System { "--system" } else { "--user" }];
    match (job, data) {
        (Job::Install(Scope::System), Data::Take) => args.extend(["--take-data", file]),
        (Job::Install(Scope::System), Data::Replace) => {
            args.extend(["--take-data", file, "--replace-data"]);
        }
        (Job::Install(Scope::User), _) if !default => args.extend(["--config", file]),
        _ => {}
    }
    args
}

/// What puts the way back that was there before the jobs `done`: the user's service, which
/// takes no rights. The computer's is not put back.
fn undo(done: &[Job]) -> Vec<Job> {
    let removed = done.contains(&Job::Remove(Scope::User));
    removed.then_some(Job::Install(Scope::User)).into_iter().collect()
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
        // (seen from here where the user may look into the service's folder; else its core
        // refuses, and the question comes then)
        let install = Job::Install(Scope::System);
        if jobs.contains(&install) && paxon_base::paths::system_config().exists() {
            let result = Err(takeover::THERE.to_string());
            let done = Done { job: install, result, left: jobs, done: Vec::new() };
            let _ = self.ui.core_service.tx.send(done);
            return (self.wake)();
        }
        self.run_core_jobs(jobs, Data::Take);
    }

    /// (A page has no core of its own to set up.)
    #[cfg(target_family = "wasm")]
    fn run_core_jobs(&mut self, _: Vec<Job>, _: Data) {}

    /// Runs `jobs` one after the other on a thread of its own, up to the first that fails: the
    /// window's own core ends first (for a service to be set up), then `paxon-core` does it,
    /// with administrator rights for the system.
    #[cfg(not(target_family = "wasm"))]
    fn run_core_jobs(&mut self, jobs: Vec<Job>, data: Data) {
        let Some(settings) = self.config_path.clone() else { return };
        let default = crate::link::service_settings(&settings).is_some();
        if jobs.iter().any(|j| matches!(j, Job::Install(_))) {
            // the link starts no core of its own meanwhile: it waits for the service's
            self.core.wait_for_service(true);
        }
        let (tx, wake) = (self.ui.core_service.tx.clone(), self.wake.clone());
        let spawned = portable::work("core service", move || {
            let one = |job: Job| {
                let program = crate::link::core_program()
                    .ok_or_else(|| "paxon-core is missing next to this program".to_string())?;
                let file = settings.to_string_lossy().into_owned();
                if matches!(job, Job::Install(_)) {
                    crate::link::end_core(&settings)?;
                }
                let args = arguments(job, data, &file, default);
                let rights =
                    matches!(job, Job::Install(Scope::System) | Job::Remove(Scope::System));
                paxon_system::elevate::run_core(&program, &args, rights)
            };
            let mut said = Vec::new();
            let mut done = None;
            for (i, &job) in jobs.iter().enumerate() {
                let result = one(job).map(|s| {
                    said.push(s);
                    said.join("\n")
                });
                let failed = result.is_err();
                let (before, left) = (jobs[..i].to_vec(), jobs[i..].to_vec());
                done = Some(Done { job, result, left, done: before });
                if failed {
                    break;
                }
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
            if done.has_data() {
                self.ask_for_data(forms, cx, done);
                continue;
            }
            self.tell_dialog_how_paxon_runs();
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

    /// The computer's service has data already: asks whether the window's take their place, and
    /// goes on with the jobs left; with Cancel Paxon runs as it did before.
    fn ask_for_data(&mut self, forms: &Forms, cx: &mut Context, done: Done) {
        let Done { left, done, .. } = done;
        let buttons = [Button::Yes, Button::No, Button::Cancel];
        let answer = move |app: &mut App, _: &Forms, _: &mut Context, r: DialogResult| {
            let (jobs, data) = match r {
                DialogResult::Yes => (left, Data::Replace),
                DialogResult::No => (left, Data::Keep),
                _ => (undo(&done), Data::Take),
            };
            if jobs.is_empty() {
                app.tell_dialog_how_paxon_runs();
            } else {
                app.run_core_jobs(jobs, data);
            }
        };
        self.ask(forms, cx, "Paxon", t::CORE_SERVICE_THERE.text(), &buttons, answer);
    }

    /// As when the computer's service was not set up as it has data already (tests).
    #[cfg(test)]
    pub(super) fn service_has_data(&mut self) {
        let job = Job::Install(Scope::System);
        let result = Err(takeover::THERE.to_string());
        let done = Done { job, result, left: vec![job], done: Vec::new() };
        self.ui.core_service.tx.send(done).unwrap();
    }

    /// The dialog of the access, still open, took the way chosen for done: it may have failed.
    fn tell_dialog_how_paxon_runs(&mut self) {
        let running = Running::here(self.config.general.core_keep_running);
        if let Some((_, d)) = self.dialogs.find_mut::<super::remote_dlg::RemoteDialog>() {
            d.runs_as(running);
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

    /// The service's data: taken over, replaced or left, as asked; only for the computer's.
    #[test]
    fn the_arguments_for_the_data() {
        let system = |data| arguments(Job::Install(Scope::System), data, "p.toml", true);
        let set_up = ["--install-service", "--system"];
        assert_eq!(system(Data::Keep), set_up);
        assert_eq!(system(Data::Take), [&set_up[..], &["--take-data", "p.toml"]].concat());
        let replace = ["--take-data", "p.toml", "--replace-data"];
        assert_eq!(system(Data::Replace), [&set_up[..], &replace].concat());
        let user = |default| arguments(Job::Install(Scope::User), Data::Replace, "p.toml", default);
        assert_eq!(user(true), ["--install-service", "--user"]);
        assert_eq!(user(false), ["--install-service", "--user", "--config", "p.toml"]);
        let remove = arguments(Job::Remove(Scope::System), Data::Replace, "p.toml", true);
        assert_eq!(remove, ["--uninstall-service", "--system"]);
    }

    /// Only the refusal for its data brings the question, and Cancel sets up again what was
    /// removed for it.
    #[test]
    fn when_the_service_has_data() {
        let (user, system) = (Job::Remove(Scope::User), Job::Install(Scope::System));
        let done =
            |job, e: &str| Done { job, result: Err(e.into()), left: vec![job], done: vec![user] };
        let refused = format!("{}, nothing taken over: x", takeover::THERE);
        assert!(done(system, &refused).has_data());
        assert!(!done(system, "no rights").has_data());
        assert!(!done(Job::Install(Scope::User), &refused).has_data());
        assert_eq!(undo(&[user]), [Job::Install(Scope::User)]);
        assert!(undo(&[]).is_empty());
    }
}
