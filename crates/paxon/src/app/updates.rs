//! New versions (crate `update`) in the running program, not in Paxon 3:
//!
//! - At a start with `general.update_check` unset the user is asked once whether Paxon may
//!   look for new versions. With their consent a thread asks GitHub at the start and then
//!   every hour (`update::INTERVAL`); Help, Check for Updates asks once, whenever clicked.
//! - A newer version is offered once (`state.update_offered`); the menu offers it again.
//!   Where Paxon can install it itself (`update::install`), Yes downloads it in another
//!   thread under a progress window and asks before Paxon quits for the installation;
//!   elsewhere Yes opens the release page.
//!
//! - A window on another computer asked this computer's core, which runs without a service,
//!   to update (`Event::UpdateProgram`, `paxon_core::upgrade`): after a notice Paxon downloads
//!   that version and installs it without asking; the new window replaces the older core.
//!
//! The threads hand their results over a channel and wake the event loop; the Wake of the
//! main window takes them ([`App::updates_wake`]) and then asks what waits
//! ([`App::updates_ask`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use crate::forms::main::id as main_win;
use crate::forms::station_progress::id as progress;
use i18n::tr;
use widgets::widget::DialogResult;
use widgets::window::{Context, FormId};

use super::App;
use super::actions::no_answer;
use super::ui::Button;
use crate::Forms;

/// A question of the updates.
enum UpdateQuestion {
    /// Whether to look for new versions (asked once).
    Consent,
    /// A new version Paxon can install: download it?
    Download(String),
    /// A new version Paxon cannot install: open its page?
    Page(String),
    /// The new version is downloaded: quit and install it?
    Install(update::Download),
}

/// What the threads report.
enum Msg {
    /// The tag of GitHub's latest release, or why there is none.
    Checked {
        manual: bool,
        result: Result<String, String>,
    },
    /// The download has come this far, in percent.
    Progress(u32),
    Downloaded {
        version: String,
        result: Result<update::Download, String>,
    },
}

pub(super) struct Updates {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    /// Set while the hourly check runs; cleared, it ends.
    auto: Option<Arc<AtomicBool>>,
    /// The question whether to check is still to be asked.
    ask: bool,
    /// The hourly check may run (never in the tests).
    hourly: bool,
    /// A check of the Help menu runs.
    manual: bool,
    /// A newer version waiting to be offered while another message is open.
    found: Option<String>,
    /// The download running: its version and progress window.
    downloading: Option<(String, Option<FormId>)>,
    /// An update a window on another computer asked for: the version and who asked.
    remote: Option<(String, String)>,
    /// The download running was asked for from another computer: installed without asking.
    unattended: bool,
    /// The setup has been started and waits for Paxon to end ([`App::finish`]).
    pub(super) installing: bool,
}

impl Updates {
    pub(super) fn new(ask: bool, hourly: bool) -> Updates {
        let (tx, rx) = mpsc::channel();
        Updates {
            tx,
            rx,
            auto: None,
            ask,
            hourly,
            manual: false,
            found: None,
            downloading: None,
            remote: None,
            unattended: false,
            installing: false,
        }
    }

    /// A question waits for the open message boxes to close.
    pub(super) fn waiting(&self) -> bool {
        self.ask || self.found.is_some()
    }
}

impl Drop for Updates {
    fn drop(&mut self) {
        if let Some(run) = &self.auto {
            run.store(false, Ordering::Relaxed);
        }
    }
}

impl App {
    /// On every Wake: the hourly check as the settings want it and the threads' results.
    pub(super) fn updates_wake(&mut self, forms: &Forms, cx: &mut Context) {
        self.sync_update_check();
        while let Ok(msg) = self.ui.updates.rx.try_recv() {
            self.update_message(forms, cx, msg);
        }
        if let Some((version, by)) = self.ui.updates.remote.take() {
            self.remote_update(forms, cx, version, by);
        }
    }

    /// This computer's core hands over the update request of `by`, a window on another
    /// computer (`Event::UpdateProgram`).
    pub(super) fn update_program(&mut self, version: String, by: String) {
        self.ui.updates.remote = Some((version, by));
        (self.wake)();
    }

    /// Downloads `version`, which `by` asked for, after a notice, and installs it without
    /// asking; where Paxon cannot, or has it, it does nothing.
    fn remote_update(&mut self, forms: &Forms, cx: &mut Context, version: String, by: String) {
        let current = update::current_version();
        if update::install().is_none()
            || update::newer(&version, &current).is_none()
            || self.ui.updates.downloading.is_some()
        {
            crate::log::info(format_args!("update to {version} asked by {by}: not done here"));
            return;
        }
        crate::log::info(format_args!("{by} updates Paxon NT to {version}"));
        let text = tr!(i18n::update::REMOTE_INSTALL, by.as_str(), version.as_str());
        self.ask(forms, cx, "Paxon", &text, &[Button::Ok], no_answer);
        self.ui.updates.unattended = true;
        self.download_update(forms, cx, version);
    }

    /// After the messages of the Wake: a question waiting, once no other message is open.
    pub(super) fn updates_ask(&mut self, forms: &Forms, cx: &mut Context) {
        if self.questions_open() || self.ui.updates.downloading.is_some() {
            return;
        }
        if std::mem::take(&mut self.ui.updates.ask) {
            let text = tr!(i18n::update::CONSENT);
            let buttons = [Button::Yes, Button::No];
            self.ask_update(forms, cx, text, &buttons, UpdateQuestion::Consent);
        } else if let Some(version) = self.ui.updates.found.take() {
            self.offer_update(forms, cx, version);
        }
    }

    /// Starts or ends the hourly check as `general.update_check` says, where it may run.
    fn sync_update_check(&mut self) {
        let wanted = self.config.general.update_check == Some(true) && self.ui.updates.hourly;
        let updates = &mut self.ui.updates;
        match (&updates.auto, wanted) {
            (None, true) => {
                let run = Arc::new(AtomicBool::new(true));
                let (tx, wake, running) = (updates.tx.clone(), self.wake.clone(), run.clone());
                let spawned =
                    std::thread::Builder::new().name("update check".into()).spawn(move || {
                        while running.load(Ordering::Relaxed) {
                            let result = update::fetch_latest();
                            if !running.load(Ordering::Relaxed)
                                || tx.send(Msg::Checked { manual: false, result }).is_err()
                            {
                                break;
                            }
                            wake();
                            std::thread::park_timeout(update::INTERVAL);
                        }
                    });
                if spawned.is_ok() {
                    updates.auto = Some(run);
                }
            }
            (Some(run), false) => {
                run.store(false, Ordering::Relaxed);
                updates.auto = None;
            }
            _ => {}
        }
    }

    /// Help, Check for Updates: asks GitHub once and says what it found.
    pub(super) fn check_updates(&mut self) {
        if self.ui.updates.manual || self.ui.updates.downloading.is_some() {
            return;
        }
        self.ui.updates.manual = true;
        let (tx, wake) = (self.ui.updates.tx.clone(), self.wake.clone());
        let spawned = std::thread::Builder::new().name("update check".into()).spawn(move || {
            let _ = tx.send(Msg::Checked { manual: true, result: update::fetch_latest() });
            wake();
        });
        if spawned.is_err() {
            self.ui.updates.manual = false;
        }
    }

    fn update_message(&mut self, forms: &Forms, cx: &mut Context, msg: Msg) {
        match msg {
            Msg::Checked { manual, result } => {
                if manual {
                    self.ui.updates.manual = false;
                }
                let current = update::current_version();
                match result {
                    Ok(tag) => match update::newer(&tag, &current) {
                        Some(version)
                            if manual || version != self.config.run.state.update_offered =>
                        {
                            self.ui.updates.found = Some(version)
                        }
                        Some(_) => {}
                        None if manual => {
                            let text = tr!(i18n::update::UP_TO_DATE, current.as_str());
                            self.ui.add_report(text);
                        }
                        None => {}
                    },
                    Err(e) if manual => {
                        self.ui.add_report(tr!(i18n::update::CHECK_FAILED, e));
                    }
                    // no network: the next hour tries again
                    Err(_) => {}
                }
            }
            Msg::Progress(percent) => {
                if let Some((version, Some(id))) = &self.ui.updates.downloading
                    && let Some(root) = cx.get(*id)
                {
                    let text =
                        tr!(i18n::update::DOWNLOADING, version.as_str(), format!("{percent} %"));
                    crate::controls::set_caption(root, progress::MESSAGE, &text);
                }
            }
            Msg::Downloaded { version, result } => {
                if let Some((_, Some(id))) = self.ui.updates.downloading.take() {
                    cx.close(id, DialogResult::Cancel);
                }
                let unattended = std::mem::take(&mut self.ui.updates.unattended);
                match result {
                    Ok(download) if unattended => {
                        let q = UpdateQuestion::Install(download);
                        self.update_answered(forms, cx, q, DialogResult::Ok);
                    }
                    Ok(download) => {
                        let mut text = tr!(i18n::update::INSTALL, version.as_str());
                        if (1..=self.model.channel_count()).any(|no| self.has_connection(no)) {
                            text = format!("{text}\r\r{}", tr!(i18n::update::INSTALL_CONNECTIONS));
                        }
                        let buttons = [Button::Ok, Button::Cancel];
                        let q = UpdateQuestion::Install(download);
                        self.ask_update(forms, cx, &text, &buttons, q);
                    }
                    Err(e) => {
                        let text = tr!(i18n::update::DOWNLOAD_FAILED, version.as_str(), e);
                        self.ui.add_report(text);
                    }
                }
            }
        }
    }

    /// Offers the new version: to install where Paxon can, else its page.
    fn offer_update(&mut self, forms: &Forms, cx: &mut Context, version: String) {
        self.config.run.state.update_offered = version.clone();
        let current = update::current_version();
        let (text, pending) = if update::install().is_some() {
            let text = tr!(i18n::update::AVAILABLE_INSTALL, version.as_str(), current.as_str());
            (text, UpdateQuestion::Download(version))
        } else {
            let text = tr!(i18n::update::AVAILABLE_PAGE, version.as_str(), current.as_str());
            (text, UpdateQuestion::Page(version))
        };
        self.ask_update(forms, cx, &text, &[Button::Yes, Button::No], pending);
    }

    /// Asks question `q` of the updates.
    fn ask_update(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        text: &str,
        buttons: &[Button],
        q: UpdateQuestion,
    ) {
        let answer = move |app: &mut App, forms: &Forms, cx: &mut Context, result| {
            app.update_answered(forms, cx, q, result)
        };
        self.ask(forms, cx, "Paxon", text, buttons, answer);
    }

    /// The answer to a question of this module.
    fn update_answered(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        pending: UpdateQuestion,
        result: DialogResult,
    ) {
        let yes = result == DialogResult::Yes;
        match pending {
            UpdateQuestion::Consent => {
                self.config.general.update_check = Some(yes);
                self.sync_update_check();
            }
            UpdateQuestion::Page(version) if yes => {
                let url = update::release_url(&version);
                if let Err(e) = self.ui.host.open_url(&url) {
                    crate::log::error(format_args!("{url}: {e}"));
                }
            }
            UpdateQuestion::Download(version) if yes => self.download_update(forms, cx, version),
            UpdateQuestion::Install(download) if result == DialogResult::Ok => {
                let Some(install) = update::install() else { return };
                match update::apply(install, &download) {
                    // the installer waits for Paxon to end
                    Ok(()) => {
                        self.ui.updates.installing = true;
                        if let Some(main) = cx.find(main_win::FORM) {
                            cx.close(main, DialogResult::Cancel);
                        }
                    }
                    Err(e) => {
                        let text = tr!(i18n::update::INSTALL_FAILED, e);
                        self.ask(forms, cx, "Paxon", &text, &[Button::Ok], no_answer);
                    }
                }
            }
            _ => {}
        }
    }

    /// Downloads `version` in another thread, under a progress window.
    fn download_update(&mut self, forms: &Forms, cx: &mut Context, version: String) {
        let Some(install) = update::install() else { return };
        if self.ui.updates.downloading.is_some() {
            return;
        }
        let window = forms.live_form(progress::FORM, None, cx.fonts()).ok().and_then(|mut d| {
            let text = tr!(i18n::update::DOWNLOADING, version.as_str(), "0 %");
            crate::controls::set_caption(&mut d, progress::MESSAGE, &text);
            let main = cx.find(main_win::FORM)?;
            Some(cx.show_owned(main, d))
        });
        self.ui.updates.downloading = Some((version.clone(), window));
        let (tx, wake) = (self.ui.updates.tx.clone(), self.wake.clone());
        let spawned = std::thread::Builder::new().name("update download".into()).spawn(move || {
            let mut shown = 0;
            let result = update::download(install, &version, |done, total| {
                let Some(total) = total.filter(|&t| t > 0) else { return };
                let percent = (done.min(total) * 100 / total) as u32;
                if percent != shown {
                    shown = percent;
                    let _ = tx.send(Msg::Progress(percent));
                    wake();
                }
            });
            let _ = tx.send(Msg::Downloaded { version, result });
            wake();
        });
        if let Err(e) = spawned {
            let version = self.ui.updates.downloading.as_ref().map(|(v, _)| v.clone());
            let version = version.unwrap_or_default();
            let _ =
                self.ui.updates.tx.send(Msg::Downloaded { version, result: Err(e.to_string()) });
        }
    }
}
