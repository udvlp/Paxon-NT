//! File › Backup ([`paxon_backup::backup`]): a backup made, one put back, the diagnosis package.
//! What is put back takes its place while no program uses the files: the window leaves it
//! beside the settings, ends the core and with it all windows, and `run_program` starts the
//! program again, which puts it in place first.

use paxcore::Command;
use paxon_backup::backup::{self, Backup, Choice, Problem, Secrets, With};
use widgets::Control;
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use i18n::backup as t;

use super::App;
use super::actions::no_answer;
use super::dialogs::Dialog;
use super::ui::{self, Button};
use crate::Forms;
use crate::controls;
use crate::forms::backup::id;
use crate::forms::backup_restore::id as restore;

/// The largest file read as a backup.
const MAX_FILE: u64 = 512 << 20;

struct BackupDialog;

struct RestoreDialog {
    backup: Backup,
}

/// Why a backup cannot be made or put back from this window.
fn problem_text(p: &Problem) -> String {
    match p {
        Problem::NoBackup => t::NO_BACKUP.text().to_string(),
        Problem::Newer(v) => i18n::tr!(t::NEWER, v),
        Problem::Damaged(e) => i18n::tr!(t::DAMAGED, e),
    }
}

/// A time of a manifest (`2026-12-24T14:35:11`) as the regional settings show it.
fn time_text(made: &str) -> String {
    made.parse::<jiff::civil::DateTime>()
        .map_or_else(|_| made.to_string(), |at| locale::current().format("ddddd t", at))
}

impl Dialog for BackupDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let Event::Click(name) = event else { return Flow::Continue };
        let said = match name.as_str() {
            id::KEYS => {
                let root = cx.root();
                let on = ui::checked(root, id::KEYS);
                ui::set_enabled(root, id::PASSWORD, on);
                ui::set_enabled(root, id::REPEAT, on);
                if on {
                    let form = cx.form();
                    cx.set_focus(form, id::PASSWORD);
                }
                None
            }
            id::MAKE => app.make_backup(cx),
            id::RESTORE => app.choose_backup(forms, cx),
            id::DIAGNOSIS => app.make_diagnosis(),
            _ => None,
        };
        if let Some(text) = said {
            app.ask(forms, cx, "Paxon", &text, &[Button::Ok], no_answer);
        }
        Flow::Continue
    }
}

impl App {
    /// File › Backup.
    pub(super) fn open_backup(&mut self, forms: &Forms, cx: &mut Context) {
        let Ok(mut root) = forms.live_form(id::FORM, None, cx.fonts()) else { return };
        let mails = self.config_path.as_deref().is_some_and(backup::has_mails);
        ui::set_checked(&mut root, id::MAILS, mails);
        ui::set_enabled(&mut root, id::MAILS, mails);
        // the files of the core on another computer, or of the computer's service, are not
        // this window's
        if !self.core_files_here() {
            for name in [id::TEXTS, id::MAILS, id::KEYS, id::MAKE, id::RESTORE] {
                ui::set_enabled(&mut root, name, false);
            }
            ui::set_caption(&mut root, id::RESTORE_NOTE, t::ELSEWHERE.text());
        }
        self.dialogs.show_modal(cx, root, BackupDialog);
    }

    /// Whether the core works with the files beside this window's settings.
    fn core_files_here(&self) -> bool {
        use paxon_system::service::{self, Scope};
        let Some(settings) = &self.config_path else { return false };
        self.link.as_ref().is_none_or(|l| l.local)
            && (paxon_link::link::service_settings(settings).is_none()
                || !service::installed(Scope::System))
    }

    /// A backup into a file the user names; what there is to tell.
    fn make_backup(&mut self, cx: &mut Context) -> Option<String> {
        let settings = self.config_path.clone()?;
        let root = cx.root();
        let with =
            With { journals: ui::checked(root, id::TEXTS), mails: ui::checked(root, id::MAILS) };
        let password = ui::checked(root, id::KEYS).then(|| ui::text(root, id::PASSWORD));
        if let Some(p) = &password
            && (p.is_empty() || *p != ui::text(root, id::REPEAT))
        {
            let form = cx.form();
            cx.set_focus(form, id::PASSWORD);
            return Some(t::PASSWORDS_DIFFER.text().to_string());
        }
        let day = jiff::ZonedDateTime::now().strftime("%Y-%m-%d");
        let path = self.save_as(t::MAKE_TITLE, &format!("Paxon {day}.zip"))?;
        // what the window has not written yet
        self.persist();
        let made = self
            .config
            .save_client(&settings)
            .map_err(|e| e.to_string())
            .and_then(|()| backup::make(&settings, with, password.as_deref()));
        Some(match made.and_then(|z| backup::save(&path, &z).map_err(|e| e.to_string())) {
            Ok(()) => i18n::tr!(t::MADE, path.display().to_string()),
            Err(e) => i18n::tr!(t::NOT_MADE, e),
        })
    }

    /// The diagnosis package, the same way.
    fn make_diagnosis(&mut self) -> Option<String> {
        let settings = self.config_path.clone()?;
        let day = jiff::ZonedDateTime::now().strftime("%Y-%m-%d");
        let path = self.save_as(t::DIAGNOSIS_TITLE, &format!("Paxon Diagnosis {day}.zip"))?;
        let core = match &self.link {
            Some(l) if !l.local => format!("on another computer, {}", l.program),
            Some(l) => format!("on this computer, {}", l.program),
            None => "on this computer".into(),
        };
        let made = backup::diagnosis(&settings, &format!("core {core}"));
        Some(match made.and_then(|z| backup::save(&path, &z).map_err(|e| e.to_string())) {
            Ok(()) => i18n::tr!(t::DIAGNOSIS_MADE, path.display().to_string()),
            Err(e) => i18n::tr!(t::NOT_MADE, e),
        })
    }

    fn save_as(&mut self, title: i18n::Id, name: &str) -> Option<std::path::PathBuf> {
        let dir = self.folders().reception;
        let mut path = self.ui.host.pick_save(title.text(), &dir, name, t::FILTER.text())?;
        if path.extension().is_none() {
            path.set_extension("zip");
        }
        Some(path)
    }

    /// A backup chosen to be put back: read, then shown ([`RestoreDialog`]).
    fn choose_backup(&mut self, forms: &Forms, cx: &mut Context) -> Option<String> {
        let dir = self.folders().reception;
        let path = self.ui.host.pick_file(t::RESTORE_TITLE.text(), &dir, t::FILTER.text())?;
        let bytes = portable::fs::metadata(&path).and_then(|m| {
            if m.len() > MAX_FILE { Ok(Vec::new()) } else { portable::fs::read(&path) }
        });
        let backup = match bytes {
            Ok(b) => Backup::read(&b),
            Err(e) => return Some(format!("{}:\r{e}", path.display())),
        };
        let backup = match backup {
            Ok(b) => b,
            Err(p) => return Some(problem_text(&p)),
        };
        let mut root = forms.live_form(restore::FORM, None, cx.fonts()).ok()?;
        let d = RestoreDialog { backup };
        d.show(&mut root);
        let s = d.backup.summary();
        for (name, on) in [
            (restore::SETTINGS, s.settings),
            (restore::STATIONS, s.stations.is_some()),
            (restore::TEXTS, s.journals > 0),
            (restore::MAILS, s.mails.is_some()),
        ] {
            ui::set_checked(&mut root, name, on);
        }
        self.dialogs.show_modal(cx, root, d);
        None
    }

    /// Whether the program is to start again after its end (a backup is put back).
    pub fn starts_again(&self) -> bool {
        self.ui.start_again
    }
}

impl RestoreDialog {
    /// What the backup holds and what of it can be chosen.
    fn show(&self, root: &mut Control) {
        let (m, s) = (&self.backup.manifest, self.backup.summary());
        let system = match m.system.as_str() {
            "windows" => "Windows",
            "macos" => "macOS",
            "linux" => "Linux",
            other => other,
        };
        let version = format!("Paxon NT {}", m.version);
        ui::set_caption(
            root,
            restore::MADE,
            &i18n::tr!(t::MADE_AT, time_text(&m.made), version, system),
        );
        let own = if s.settings {
            i18n::tr!(t::OWN, s.calls.join(", "), s.devices)
        } else {
            String::new()
        };
        ui::set_caption(root, restore::OWN, &own);
        let locked = self.backup.locked();
        let passwords = match (locked, m.secrets) {
            (true, _) => t::LOCKED,
            (false, Secrets::None) => t::WITHOUT_PASSWORDS,
            (false, _) => t::WITH_PASSWORDS,
        };
        ui::set_caption(root, restore::PASSWORDS, passwords.text());
        for name in [restore::PASSWORD_LABEL, restore::PASSWORD, restore::UNLOCK] {
            controls::set_visible(root, name, locked);
        }
        let stations = i18n::tr!(t::STATIONS, s.stations.unwrap_or(0));
        ui::set_caption(root, restore::STATIONS, &stations);
        ui::set_caption(root, restore::TEXTS, &i18n::tr!(t::TEXTS, s.journals));
        ui::set_caption(root, restore::MAILS, &i18n::tr!(t::MAILS, s.mails.unwrap_or(0)));
        for (name, there) in [
            (restore::SETTINGS, s.settings),
            (restore::STATIONS, s.stations.is_some()),
            (restore::TEXTS, s.journals > 0),
            (restore::MAILS, s.mails.is_some()),
            (restore::KEYS, s.keys),
        ] {
            ui::set_enabled(root, name, there);
        }
        self.check(root);
    }

    /// Nothing chosen: nothing to put back.
    fn check(&self, root: &mut Control) {
        let c = choice(root);
        let any = c.settings || c.stations || c.journals || c.mails || c.keys;
        ui::set_enabled(root, restore::OK, any);
    }

    /// Takes the passwords out with the password typed in; false: it is not the one.
    fn unlock(&mut self, cx: &mut Context) -> bool {
        let password = ui::text(cx.root(), restore::PASSWORD);
        let open = self.backup.unlock(&password);
        if open {
            self.show(cx.root());
        }
        open
    }
}

fn choice(root: &Control) -> Choice {
    Choice {
        settings: ui::checked(root, restore::SETTINGS),
        stations: ui::checked(root, restore::STATIONS),
        journals: ui::checked(root, restore::TEXTS),
        mails: ui::checked(root, restore::MAILS),
        keys: ui::checked(root, restore::KEYS),
    }
}

impl Dialog for RestoreDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let Event::Click(name) = event else { return Flow::Continue };
        match name.as_str() {
            restore::UNLOCK | restore::OK => {
                // a password typed in is meant, also without the button beside it
                let typed = !ui::text(cx.root(), restore::PASSWORD).is_empty();
                if self.backup.locked() && (typed || name == restore::UNLOCK) && !self.unlock(cx) {
                    let form = cx.form();
                    cx.set_focus(form, restore::PASSWORD);
                    let text = t::WRONG_PASSWORD.text();
                    app.ask(forms, cx, "Paxon", text, &[Button::Ok], no_answer);
                    return Flow::Continue;
                }
                if name == restore::UNLOCK {
                    return Flow::Continue;
                }
                let Some(settings) = app.config_path.clone() else { return Flow::Continue };
                if let Err(e) = backup::stage(&settings, &self.backup, choice(cx.root())) {
                    let text = i18n::tr!(t::NOT_RESTORED, e);
                    app.ask(forms, cx, "Paxon", &text, &[Button::Ok], no_answer);
                    return Flow::Continue;
                }
                // the windows close when the core has ended (`core_ended`)
                let sent = app.core.send(Command::Shutdown { keep_links: true });
                if !sent {
                    backup::unstage(&settings);
                    app.change_sent(sent);
                    return Flow::Continue;
                }
                app.ui.start_again = true;
                Flow::Close(DialogResult::Ok)
            }
            _ => {
                self.check(cx.root());
                Flow::Continue
            }
        }
    }
}
