//! A new version: its button in the menu bar, and the Linux packages, installed by the window
//! (`crate::packages`), with scripts in place of `pkexec` and the core program.

use super::*;
use crate::packages::Packages;

/// The question or message shown.
fn message(r: &mut Rig) -> String {
    let msg = r.form(msg_box::FORM);
    r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string()
}

/// The hourly check, or the menu's (`manual`), finds the release `tag`.
fn checked(r: &mut Rig, manual: bool, tag: &str) {
    r.app.ui.updates.checked(manual, tag);
    let main = r.main;
    r.event(main, AppEvent::Wake);
}

/// The version on the button in the menu bar, if that shows.
fn button(r: &mut Rig) -> Option<String> {
    let main = r.main;
    let item = r.root(main).find_item(main_win::UPDATE_BUTTON).unwrap();
    item.visible.then(|| item.caption.clone())
}

/// The menu's check offers 99.0.1, which `packages` would install (none: installed another way).
fn offer(r: &mut Rig, packages: Option<Packages>) {
    r.app.ui.updates.packages = Box::new(move || packages.clone());
    checked(r, true, "v99.0.1");
}

/// The hourly check finds 99.0.1 and its button is clicked.
fn click(r: &mut Rig, packages: Option<Packages>) {
    r.app.ui.updates.packages = Box::new(move || packages.clone());
    checked(r, false, "v99.0.1");
    assert!(r.h.find(msg_box::FORM).is_none(), "asked without a click");
    let main = r.main;
    r.click(main, main_win::UPDATE_BUTTON);
}

fn answer(r: &mut Rig, result: DialogResult) {
    let msg = r.form(msg_box::FORM);
    r.close(msg, result);
}

/// The hourly check asks nothing: the version shows left of the core switcher until there is a
/// newer one or none; a click opens its page where the window cannot install. The menu's check
/// asks at once.
#[test]
fn a_new_version_is_a_button_in_the_menu_bar() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let bar = r.root(main).bar(main_win::MENU_BAR).unwrap();
    let at = |name: &str| bar.items.iter().position(|i| i.name == name).unwrap();
    assert_eq!(at(main_win::UPDATE_BUTTON) + 1, at(main_win::CORE_MENU));
    assert_eq!(button(&mut r), None);
    click(&mut r, None);
    assert!(r.h.find(msg_box::FORM).is_none());
    assert_eq!(r.calls.borrow().urls, [update::release_url("99.0.1")]);
    assert_eq!(button(&mut r).as_deref(), Some("99.0.1"));
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        r.root(main).render(&fonts).save_png(Path::new(&dir).join("update.png")).unwrap();
    }
    checked(&mut r, false, "v99.0.2");
    assert_eq!(button(&mut r).as_deref(), Some("99.0.2"));
    assert!(r.h.find(msg_box::FORM).is_none());
    // the release withdrawn
    checked(&mut r, false, "v4.0.1");
    assert_eq!(button(&mut r), None);
    checked(&mut r, true, "v99.0.2");
    assert!(message(&mut r).contains("99.0.2"));
    answer(&mut r, DialogResult::No);
    assert_eq!(button(&mut r).as_deref(), Some("99.0.2"));
}

/// Where the window cannot install, the release page is offered.
#[test]
fn elsewhere_the_page_is_offered() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    offer(&mut r, None);
    let text = message(&mut r);
    assert!(text.contains("99.0.1") && text.contains("im Browser öffnen?"), "{text}");
    answer(&mut r, DialogResult::Yes);
    assert_eq!(r.calls.borrow().urls, [update::release_url("99.0.1")]);
}

/// Declined, nothing is run and nothing opened.
#[test]
fn the_packages_are_offered_and_declined() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.connect(1, "TEST2");
    let none = PathBuf::from("/no/such/program");
    offer(&mut r, Some(Packages { pkexec: none.clone(), core: none.clone(), window: none }));
    let text = message(&mut r);
    assert!(text.contains("99.0.1") && text.contains("nach dem Passwort"), "{text}");
    answer(&mut r, DialogResult::No);
    assert!(r.h.find(msg_box::FORM).is_none() && r.calls.borrow().urls.is_empty());
    assert!(r.h.find(crate::forms::station_progress::id::FORM).is_none());
}

#[cfg(unix)]
mod installed {
    use super::*;
    use crate::forms::station_progress::id as progress;
    use portable::time::{Duration, Instant};
    use std::os::unix::fs::PermissionsExt;

    /// Scripts in `dir`: `pkexec` runs `body`, the core tells the version in the file `version`.
    fn scripts(dir: &Path, body: &str) -> Packages {
        let script = |name: &str, body: &str| {
            let path = dir.join(name);
            portable::fs::write(&path, format!("#!/bin/sh\ncd '{}'\n{body}\n", dir.display()))
                .unwrap();
            portable::fs::set_permissions(&path, portable::fs::Permissions::from_mode(0o755))
                .unwrap();
            path
        };
        portable::fs::write(dir.join("version"), "4.0.1").unwrap();
        Packages {
            pkexec: script("pkexec", body),
            core: script("paxon-core", "echo \"Paxon NT $(cat version)\""),
            // (started once the test has ended)
            window: "/bin/true".into(),
        }
    }

    /// Yes to the offer, then what is said once `body` has run in place of `pkexec`.
    fn install(r: &mut Rig, dir: &Path, body: &str) -> String {
        // (it ends once the progress window has been looked at)
        let body = format!("while [ ! -e seen ]; do sleep 0.05; done\n{body}");
        offer(r, Some(scripts(dir, &body)));
        answer(r, DialogResult::Yes);
        let shown = r.form(progress::FORM);
        let text = r.root(shown).find(progress::MESSAGE).unwrap().caption().to_string();
        assert_eq!(text, "Installiere Paxon NT 99.0.1...");
        portable::fs::write(dir.join("seen"), "").unwrap();
        let (main, begun) = (r.main, Instant::now());
        while r.h.find(msg_box::FORM).is_none() {
            assert!(begun.elapsed() < Duration::from_secs(20), "nothing said");
            std::thread::sleep(Duration::from_millis(20));
            r.event(main, AppEvent::Wake);
        }
        assert!(r.h.find(progress::FORM).is_none());
        message(r)
    }

    /// Installed, Paxon asks before it ends to start again; Cancel leaves it running.
    #[test]
    fn paxon_starts_again_when_told_to() {
        let fonts = crate::resources::fonts();
        let dir = tempfile::tempdir().unwrap();
        let mut r = Rig::new(&fonts);
        let body = "printf %s \"$4\" > version";
        let text = install(&mut r, dir.path(), body);
        assert!(text.starts_with("Paxon NT 99.0.1 ist installiert."), "{text}");
        answer(&mut r, DialogResult::Cancel);
        assert!(r.h.find(main_win::FORM).is_some() && !r.app.ui.updates.packages_installed);
        // offered again: installed already, nobody asks for the password
        let text = install(&mut r, dir.path(), body);
        assert!(text.starts_with("Paxon NT 99.0.1 ist installiert."), "{text}");
        answer(&mut r, DialogResult::Ok);
        assert!(r.app.ui.updates.packages_installed);
        assert!(r.h.find(main_win::FORM).is_none());
    }

    /// The button installs and starts again without a question, also with a connection: the
    /// core keeps it.
    #[test]
    fn the_button_installs_at_once() {
        let fonts = crate::resources::fonts();
        let dir = tempfile::tempdir().unwrap();
        let mut r = Rig::new(&fonts);
        r.connect(1, "TEST2");
        click(&mut r, Some(scripts(dir.path(), "printf %s \"$4\" > version")));
        let (main, begun) = (r.main, Instant::now());
        while !r.app.ui.updates.packages_installed {
            assert!(begun.elapsed() < Duration::from_secs(20), "not installed");
            assert!(r.h.find(msg_box::FORM).is_none(), "asked");
            std::thread::sleep(Duration::from_millis(20));
            r.event(main, AppEvent::Wake);
        }
        assert!(r.h.find(main_win::FORM).is_none());
    }

    /// A release published while the question was open is installed at once.
    #[test]
    fn a_release_published_meanwhile_is_installed() {
        let fonts = crate::resources::fonts();
        let dir = tempfile::tempdir().unwrap();
        let mut r = Rig::new(&fonts);
        r.app.ui.updates.latest = std::sync::Arc::new(|| Ok("v99.0.2".into()));
        offer(&mut r, Some(scripts(dir.path(), "printf %s \"$4\" > version")));
        // the hourly check has found it as well
        r.app.ui.updates.checked(false, "v99.0.2");
        answer(&mut r, DialogResult::Yes);
        let (main, begun) = (r.main, Instant::now());
        while r.h.find(msg_box::FORM).is_none() {
            assert!(begun.elapsed() < Duration::from_secs(20), "nothing said");
            std::thread::sleep(Duration::from_millis(20));
            r.event(main, AppEvent::Wake);
        }
        let text = message(&mut r);
        assert!(text.starts_with("Paxon NT 99.0.2 ist installiert."), "{text}");
        answer(&mut r, DialogResult::Cancel);
        r.event(main, AppEvent::Wake);
        assert!(r.h.find(msg_box::FORM).is_none(), "offered again");
    }

    /// A password dialog cancelled and a failed installation are told with the reason; Paxon
    /// goes on.
    #[test]
    fn what_went_wrong_is_told() {
        let fonts = crate::resources::fonts();
        let dir = tempfile::tempdir().unwrap();
        let mut r = Rig::new(&fonts);
        let text = install(&mut r, dir.path(), "exit 126");
        assert!(text.contains("nicht installiert") && text.contains("abgebrochen"), "{text}");
        answer(&mut r, DialogResult::Ok);
        let text = install(&mut r, dir.path(), "echo 'E: no space left' >&2; exit 1");
        assert!(text.contains("E: no space left"), "{text}");
        answer(&mut r, DialogResult::Ok);
        assert!(r.h.find(main_win::FORM).is_some() && r.calls.borrow().urls.is_empty());
    }

    /// Without a polkit agent the release page has to do.
    #[test]
    fn without_an_agent_the_page_is_offered() {
        let fonts = crate::resources::fonts();
        let dir = tempfile::tempdir().unwrap();
        let mut r = Rig::new(&fonts);
        let body = "echo 'No authentication agent found.' >&2; exit 127";
        let text = install(&mut r, dir.path(), body);
        assert!(text.contains("No authentication agent") && text.contains("Browser"), "{text}");
        answer(&mut r, DialogResult::Yes);
        assert_eq!(r.calls.borrow().urls, [update::release_url("99.0.1")]);
    }
}
