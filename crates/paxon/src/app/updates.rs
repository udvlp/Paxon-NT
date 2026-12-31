//! New versions (crate `update`) in the running program, not in Paxon 3:
//!
//! - While `general.update_check` is unset a band over the consoles asks whether Paxon may look
//!   for new versions (`main_win::UPDATE_BAND`), until it is answered or set in the settings. With their consent a thread asks GitHub at the start and then
//!   every hour (`update::INTERVAL`); Help, Check for Updates asks once, whenever clicked.
//! - A newer version shows as a button with its number left of the core switcher
//!   (`main_win::UPDATE_BUTTON`). A click on it downloads and installs it, or opens the release
//!   page where Paxon cannot, without a question: the connections go on after the start again
//!   (the core keeps them, `host::keep_links`). The same button updates the core on
//!   another computer that is older than the window (`core_update.rs`), once the window itself
//!   has nothing newer.
//! - The menu's check offers a newer version. Where Paxon can install it itself
//!   (`update::install`), Yes downloads it in another thread under a progress window and asks
//!   before Paxon quits for the installation.
//!   Installed from the Linux packages (`crate::packages`), Yes has the system ask for the
//!   password and the packages' core program install the new version while Paxon goes on;
//!   then Paxon asks before it starts again. Elsewhere, and where the system cannot ask for the
//!   password, Yes opens the release page.
//!
//!   GitHub is asked once more after Yes: what is installed is the newest version then, not the
//!   one the question named, however long that has been open.
//!
//! - A window on another computer asked this computer's core, which runs without a service,
//!   to update (`Event::UpdateProgram`, `paxon_system::upgrade`): after a notice Paxon downloads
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
use super::link_band::place_buttons;
use super::ui::Button;
use crate::Forms;
use crate::packages::{Failure, Packages};

/// A question of the updates.
enum UpdateQuestion {
    /// A new version Paxon can install: download it?
    Download(String),
    /// A new version Paxon cannot install: open its page?
    Page(String),
    /// The new version is downloaded: quit and install it?
    Install(update::Download),
    /// A new version of the Linux packages: download and install it?
    Packages(Packages, String),
    /// The Linux packages are installed: quit and start the new version?
    Restart(Packages),
}

/// What the threads report.
enum Msg {
    /// The tag of GitHub's latest release, or why there is none.
    Checked {
        manual: bool,
        result: Result<String, String>,
    },
    /// GitHub has a newer version by now than the one offered: that one is taken.
    Newer(String),
    /// The download has come this far, in percent.
    Progress(u32),
    Downloaded {
        version: String,
        result: Result<update::Download, String>,
    },
    /// The Linux packages of `version` are installed, or not.
    Installed {
        packages: Packages,
        version: String,
        result: Result<(), Failure>,
    },
}

/// Why the Linux packages of `version` were not installed, for the user.
pub(crate) fn not_installed(version: &str, failure: &Failure) -> String {
    match failure {
        Failure::Cancelled => tr!(i18n::update::PACKAGES_CANCELLED, version),
        Failure::NoWay(e) => tr!(i18n::update::PACKAGES_NO_WAY, version, e.as_str()),
        Failure::Failed(e) => tr!(i18n::update::INSTALL_FAILED, e.as_str()),
    }
}

#[cfg(not(target_family = "wasm"))]
fn relaunch(window: &std::path::Path, args: &[String]) -> Result<(), String> {
    update::relaunch(window, &crate::args::again(args))
}

#[cfg(target_family = "wasm")]
fn relaunch(_: &std::path::Path, _: &[String]) -> Result<(), String> {
    Err("a page".into())
}

/// Asks for the tag of the latest release.
type Latest = Arc<dyn Fn() -> Result<String, String> + Send + Sync>;

/// The version to install after `offered` was accepted: the latest one if it is newer by now.
/// Without an answer it is the one offered.
fn newest(offered: String, latest: &Latest, tx: &Sender<Msg>, wake: &dyn Fn()) -> String {
    let Some(newer) = latest().ok().and_then(|tag| update::newer(&tag, &offered)) else {
        return offered;
    };
    let _ = tx.send(Msg::Newer(newer.clone()));
    wake();
    newer
}

pub(super) struct Updates {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    /// Set while the hourly check runs; cleared, it ends.
    auto: Option<Arc<AtomicBool>>,
    /// The band asks whether to check while the settings do not say it (not in the tests).
    ask: bool,
    /// The hourly check may run (never in the tests).
    hourly: bool,
    /// A check of the Help menu runs.
    manual: bool,
    /// The newer version there is: on the button in the menu bar.
    available: Option<String>,
    /// The version the menu's check found, waiting to be offered while another message is open.
    found: Option<String>,
    /// The download or the installation of packages running: its version and progress window.
    downloading: Option<(String, Option<FormId>)>,
    /// An update a window on another computer asked for: the version and who asked.
    remote: Option<(String, String)>,
    /// The installation running was begun with the button or asked for from another computer:
    /// it goes on without asking.
    unattended: bool,
    /// The setup has been started and waits for Paxon to end ([`App::finish`]).
    pub(super) installing: bool,
    /// The way to install the Linux packages, if this program is of them (none in the tests,
    /// unless they set one).
    pub(super) packages: Box<dyn Fn() -> Option<Packages>>,
    /// Where the latest release is asked for after a Yes (the tests answer themselves).
    pub(super) latest: Latest,
    /// The Linux packages have been updated and Paxon ends to start again ([`App::finish`]).
    pub(super) packages_installed: bool,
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
            available: None,
            found: None,
            downloading: None,
            remote: None,
            unattended: false,
            installing: false,
            packages: Box::new(move || hourly.then(crate::packages::here).flatten()),
            latest: Arc::new(move || match hourly {
                true => update::fetch_latest(),
                false => Err("not asked".into()),
            }),
            packages_installed: false,
        }
    }

    /// A check found the release `tag` (the tests).
    #[cfg(test)]
    pub(super) fn checked(&self, manual: bool, tag: &str) {
        let _ = self.tx.send(Msg::Checked { manual, result: Ok(tag.into()) });
    }

    /// A question waits for the open message boxes to close.
    pub(super) fn waiting(&self) -> bool {
        self.found.is_some()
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
        self.show_update_band(cx);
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
        // (the version asked for: the window there has it)
        self.download_update(forms, cx, version, false);
    }

    /// The button of the new version in the menu bar as it stands now: this program's, else the
    /// one for an older core.
    pub(super) fn show_update(&self, cx: &mut Context) {
        let update = if let Some(version) = &self.ui.updates.available {
            let here = update::install().is_some() || (self.ui.updates.packages)().is_some();
            let hint = if here {
                tr!(i18n::update::BUTTON_INSTALL, version.as_str())
            } else {
                tr!(i18n::update::BUTTON_PAGE, version.as_str())
            };
            Some((version.clone(), hint, true))
        } else {
            self.older_core().map(|core| {
                let (name, mine) = (self.update_target(), update::current_version());
                let installing = self.ui.core_updates.installing.clone();
                let enabled = installing.is_none();
                let hint = installing
                    .unwrap_or_else(|| tr!(i18n::update::BUTTON_CORE, &name, &core, &mine));
                (tr!(i18n::update::BUTTON_CORE_CAPTION, mine.as_str()), hint, enabled)
            })
        };
        if let Some(main) = cx.find(main_win::FORM)
            && let Some(root) = cx.get(main)
        {
            super::menu_marks::show_update(root, update);
        }
    }

    /// The band that asks whether to look for new versions, shown while the settings do not
    /// say it.
    pub(super) fn show_update_band(&self, cx: &mut Context) {
        let shown = self.ui.updates.ask && self.config.general.update_check.is_none();
        let fonts = cx.fonts();
        let other = |c: &widgets::Control| {
            c.find(main_win::UPDATE_BAND).is_some_and(|band| band.visible != shown)
        };
        if let Some(main) = cx.find(main_win::FORM)
            && cx.peek(main).is_some_and(other)
            && let Some(root) = cx.get(main)
        {
            crate::controls::set_visible(root, main_win::UPDATE_BAND, shown);
            root.layout(fonts);
            let texts = [main_win::UPDATE_BAND_ASK, main_win::UPDATE_BAND_NOTE];
            let buttons = [main_win::UPDATE_BAND_NO, main_win::UPDATE_BAND_YES];
            let face = fonts.dialog(false);
            place_buttons(root, main_win::UPDATE_BAND, &texts, &buttons, 64, &face);
        }
    }

    /// A button of the band (`name`) answers it; false for any other control.
    pub(super) fn update_band_click(&mut self, cx: &mut Context, name: &str) -> bool {
        let yes = match name {
            main_win::UPDATE_BAND_YES => true,
            main_win::UPDATE_BAND_NO => false,
            _ => return false,
        };
        self.config.general.update_check = Some(yes);
        self.sync_update_check();
        self.show_update_band(cx);
        // (the button had the focus)
        self.focus_input(cx, false);
        true
    }

    /// The button of the new version (`name`) installs it; false for any other control.
    pub(super) fn update_click(&mut self, forms: &Forms, cx: &mut Context, name: &str) -> bool {
        if name != main_win::UPDATE_BUTTON {
            return false;
        }
        if self.ui.updates.downloading.is_some() {
            return true;
        }
        let Some(version) = self.ui.updates.available.clone() else {
            self.request_core_update();
            return true;
        };
        if update::install().is_some() {
            self.ui.updates.unattended = true;
            self.download_update(forms, cx, version, true);
        } else if let Some(packages) = (self.ui.updates.packages)() {
            self.ui.updates.unattended = true;
            self.install_packages(forms, cx, packages, version);
        } else {
            self.update_answered(forms, cx, UpdateQuestion::Page(version), DialogResult::Yes);
        }
        true
    }

    /// After the messages of the Wake: a question waiting, once no other message is open.
    pub(super) fn updates_ask(&mut self, forms: &Forms, cx: &mut Context) {
        if self.questions_open() || self.ui.updates.downloading.is_some() {
            return;
        }
        if let Some(version) = self.ui.updates.found.take() {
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
                let spawned = portable::work("update check", move || {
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
        let spawned = portable::work("update check", move || {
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
                    Ok(tag) => {
                        let newer = update::newer(&tag, &current);
                        if manual {
                            match &newer {
                                Some(version) => self.ui.updates.found = Some(version.clone()),
                                None => {
                                    let text = tr!(i18n::update::UP_TO_DATE, current.as_str());
                                    self.ui.add_report(text);
                                }
                            }
                        }
                        self.ui.updates.available = newer;
                        self.show_update(cx);
                    }
                    Err(e) if manual => {
                        self.ui.add_report(tr!(i18n::update::CHECK_FAILED, e));
                    }
                    // no network: the next hour tries again
                    Err(_) => {}
                }
            }
            Msg::Newer(version) => {
                // (the menu's check may have found it meanwhile)
                self.ui.updates.found = None;
                self.ui.updates.available = Some(version.clone());
                self.show_update(cx);
                if let Some((v, window)) = &mut self.ui.updates.downloading {
                    *v = version.clone();
                    if let Some(root) = window.and_then(|id| cx.get(id)) {
                        let text = match update::install() {
                            Some(_) => tr!(i18n::update::DOWNLOADING, version.as_str(), "0 %"),
                            None => tr!(i18n::update::INSTALLING, version.as_str()),
                        };
                        crate::controls::set_caption(root, progress::MESSAGE, &text);
                    }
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
                        let text = tr!(i18n::update::INSTALL, version.as_str());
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
            Msg::Installed { packages, version, result } => {
                if let Some((_, Some(id))) = self.ui.updates.downloading.take() {
                    cx.close(id, DialogResult::Cancel);
                }
                let unattended = std::mem::take(&mut self.ui.updates.unattended);
                match result {
                    Ok(()) if unattended => {
                        let q = UpdateQuestion::Restart(packages);
                        self.update_answered(forms, cx, q, DialogResult::Ok);
                    }
                    Ok(()) => {
                        let text = tr!(i18n::update::PACKAGES_INSTALLED, version.as_str());
                        let buttons = [Button::Ok, Button::Cancel];
                        let q = UpdateQuestion::Restart(packages);
                        self.ask_update(forms, cx, &text, &buttons, q);
                    }
                    Err(failure) => {
                        crate::log::error(format_args!("update to {version}: {failure:?}"));
                        let text = not_installed(&version, &failure);
                        if matches!(failure, Failure::NoWay(_)) {
                            let text = format!("{text}\r\r{}", i18n::update::OPEN_PAGE.text());
                            let q = UpdateQuestion::Page(version);
                            self.ask_update(forms, cx, &text, &[Button::Yes, Button::No], q);
                        } else {
                            self.ui.add_report(text);
                        }
                    }
                }
            }
        }
    }

    /// Offers the new version: to install where Paxon can, else its page.
    fn offer_update(&mut self, forms: &Forms, cx: &mut Context, version: String) {
        let current = update::current_version();
        let (text, pending) = if update::install().is_some() {
            let text = tr!(i18n::update::AVAILABLE_INSTALL, version.as_str(), current.as_str());
            (text, UpdateQuestion::Download(version))
        } else if let Some(packages) = (self.ui.updates.packages)() {
            let text = tr!(i18n::update::AVAILABLE_PACKAGES, version.as_str(), current.as_str());
            (text, UpdateQuestion::Packages(packages, version))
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
            UpdateQuestion::Page(version) if yes => {
                let url = update::release_url(&version);
                if let Err(e) = self.ui.host.open_url(&url) {
                    crate::log::error(format_args!("{url}: {e}"));
                }
            }
            UpdateQuestion::Download(version) if yes => {
                self.download_update(forms, cx, version, true)
            }
            UpdateQuestion::Packages(packages, version) if yes => {
                self.install_packages(forms, cx, packages, version)
            }
            UpdateQuestion::Restart(packages) if result == DialogResult::Ok => {
                let args: Vec<String> = std::env::args().skip(1).collect();
                match relaunch(&packages.window, &args) {
                    // the shell waits for Paxon to end
                    Ok(()) => {
                        self.ui.updates.packages_installed = true;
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

    /// `text` in a progress window, while `version` is downloaded or installed.
    fn show_update_progress(&mut self, forms: &Forms, cx: &mut Context, version: &str, text: &str) {
        let window = forms.live_form(progress::FORM, None, cx.fonts()).ok().and_then(|mut d| {
            crate::controls::set_caption(&mut d, progress::MESSAGE, text);
            let main = cx.find(main_win::FORM)?;
            Some(cx.show_owned(main, d))
        });
        self.ui.updates.downloading = Some((version.to_string(), window));
    }

    /// Has the Linux packages of `version` installed in another thread, under a progress
    /// window; the system asks for the password.
    fn install_packages(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        packages: Packages,
        version: String,
    ) {
        if self.ui.updates.downloading.is_some() {
            return;
        }
        let text = tr!(i18n::update::INSTALLING, version.as_str());
        self.show_update_progress(forms, cx, &version, &text);
        let (tx, wake) = (self.ui.updates.tx.clone(), self.wake.clone());
        let latest = self.ui.updates.latest.clone();
        let (own, asked) = (packages.clone(), version.clone());
        let spawned = portable::work("update packages", move || {
            let version = newest(version, &latest, &tx, &*wake);
            let result = packages.install(&version);
            let _ = tx.send(Msg::Installed { packages, version, result });
            wake();
        });
        if let Err(e) = spawned {
            let result = Err(Failure::Failed(e.to_string()));
            let _ =
                self.ui.updates.tx.send(Msg::Installed { packages: own, version: asked, result });
            (self.wake)();
        }
    }

    /// Downloads `version` in another thread, under a progress window; `or_newer`: the latest
    /// release, if that is newer by now.
    fn download_update(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        version: String,
        or_newer: bool,
    ) {
        let Some(install) = update::install() else { return };
        if self.ui.updates.downloading.is_some() {
            return;
        }
        let text = tr!(i18n::update::DOWNLOADING, version.as_str(), "0 %");
        self.show_update_progress(forms, cx, &version, &text);
        let (tx, wake) = (self.ui.updates.tx.clone(), self.wake.clone());
        let latest = self.ui.updates.latest.clone();
        let spawned = portable::work("update download", move || {
            let version = if or_newer { newest(version, &latest, &tx, &*wake) } else { version };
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A version published while the question was open is taken in place of the one it named;
    /// an older one (a release withdrawn) or no answer changes nothing.
    #[test]
    fn a_release_published_meanwhile_is_taken() {
        let take = |answer: Result<&str, &str>| {
            let answer = answer.map(str::to_string).map_err(str::to_string);
            let latest: Latest = Arc::new(move || answer.clone());
            let (tx, rx) = mpsc::channel();
            let version = newest("4.0.4052".into(), &latest, &tx, &|| {});
            let told = rx.try_iter().next().map(|m| match m {
                Msg::Newer(v) => v,
                _ => unreachable!(),
            });
            (version, told)
        };
        assert_eq!(take(Ok("v4.0.4053")), ("4.0.4053".into(), Some("4.0.4053".into())));
        for same in [Ok("v4.0.4052"), Ok("v4.0.4051"), Err("no network")] {
            assert_eq!(take(same), ("4.0.4052".into(), None));
        }
    }
}
