//! File › Backup: made with a password, shown and put back; the core and the windows end, the
//! next start puts it in place.

use super::*;
use crate::forms::backup::id as backup;
use crate::forms::backup_restore::id as restore;
use i18n::backup as t;

/// The program on settings of its own with the call `call`.
fn rig<'f>(fonts: &'f Fonts, dir: &Path, call: &str) -> Rig<'f> {
    let settings = dir.join("paxon.toml");
    let c = config::Config {
        my_calls: vec![config::MyCall { call: call.into(), ssids: vec![0] }],
        ..Default::default()
    };
    c.save(&settings).unwrap();
    let mut db = stationdb::StationDatabase::new();
    db.add("DB0ABC").unwrap();
    portable::fs::create_dir_all(dir.join("Database")).unwrap();
    portable::fs::write(dir.join("Database/Stations.json"), db.to_json()).unwrap();
    portable::fs::write(dir.join("paxon-relay.key"), call).unwrap();
    portable::fs::create_dir_all(dir.join("paxon-mailbox/mail/ALL")).unwrap();
    portable::fs::write(dir.join("paxon-mailbox/mail/ALL/000001.msg"), call).unwrap();
    Rig::with(fonts, c, Some(settings))
}

/// The text of the message box open now, closed.
fn told(r: &mut Rig) -> String {
    let d = r.form(msg_box::FORM);
    let text = caption(r.root(d), msg_box::MESSAGE);
    r.close(d, DialogResult::Ok);
    text
}

#[test]
fn a_backup_made_and_put_back() {
    let fonts = crate::resources::fonts();
    let dir = temp_dir("backup");
    let zip = dir.join("made");
    let mut r = rig(&fonts, &dir, "DL1ABC");
    r.calls.borrow_mut().save = Some(zip.clone());
    r.menu(main_win::BACKUP_ITEM);
    let d = r.form(backup::FORM);
    // two passwords that differ
    ui::set_checked(r.root(d), backup::KEYS, true);
    r.click(d, backup::KEYS);
    assert!(ui::enabled(r.root(d), backup::REPEAT));
    ui::set_text(r.root(d), backup::PASSWORD, "geheim");
    r.click(d, backup::MAKE);
    assert_eq!(told(&mut r), t::PASSWORDS_DIFFER.text());
    ui::set_text(r.root(d), backup::REPEAT, "geheim");
    r.click(d, backup::MAKE);
    let zip = zip.with_extension("zip");
    assert!(told(&mut r).contains("made.zip") && zip.is_file());

    // another computer: what is no backup, then this one
    let other = temp_dir("backup-other");
    let mut r = rig(&fonts, &other, "DK9XYZ");
    r.menu(main_win::BACKUP_ITEM);
    let d = r.form(backup::FORM);
    r.calls.borrow_mut().file = Some(other.join("paxon.toml"));
    r.click(d, backup::RESTORE);
    assert_eq!(told(&mut r), t::NO_BACKUP.text());
    r.calls.borrow_mut().file = Some(zip);
    r.click(d, backup::RESTORE);
    let p = r.form(restore::FORM);
    assert!(caption(r.root(p), restore::OWN).contains("DL1ABC"));
    assert!(caption(r.root(p), restore::STATIONS).contains("(1)"));
    let on = |r: &mut Rig| {
        [restore::SETTINGS, restore::STATIONS, restore::MAILS, restore::TEXTS, restore::KEYS]
            .map(|n| (ui::enabled(r.root(p), n), ui::checked(r.root(p), n)))
    };
    // no texts in it; the keys only with the password, and never chosen by itself
    let (yes, no) = ((true, true), (false, false));
    assert_eq!(on(&mut r), [yes, yes, yes, no, no]);
    assert!(caption(r.root(p), restore::MAILS).contains("(1)"));
    ui::set_text(r.root(p), restore::PASSWORD, "falsch");
    r.click(p, restore::OK);
    assert_eq!(told(&mut r), t::WRONG_PASSWORD.text());
    r.core.take_sent();
    ui::set_text(r.root(p), restore::PASSWORD, "geheim");
    r.click(p, restore::UNLOCK);
    assert_eq!(on(&mut r)[4], (true, false));
    assert_eq!(caption(r.root(p), restore::PASSWORDS), t::WITH_PASSWORDS.text());
    // nothing chosen: nothing to do
    for n in [restore::SETTINGS, restore::STATIONS, restore::MAILS] {
        ui::set_checked(r.root(p), n, false);
        r.click(p, n);
    }
    assert!(!ui::enabled(r.root(p), restore::OK));
    ui::set_checked(r.root(p), restore::SETTINGS, true);
    r.click(p, restore::SETTINGS);
    assert!(!r.app.starts_again());
    r.click(p, restore::OK);
    let sent = r.core.take_sent();
    assert!(sent.iter().any(|c| matches!(c, Command::Shutdown { keep_links: true })), "{sent:?}");
    assert!(r.app.starts_again());

    // the next start
    let settings = other.join("paxon.toml");
    let call = || config::Config::load(&settings).unwrap().my_calls[0].call.clone();
    assert_eq!(call(), "DK9XYZ");
    paxon_backup::backup::apply_staged(&settings, std::time::Duration::ZERO).unwrap().unwrap();
    assert_eq!(call(), "DL1ABC");
    assert_eq!(portable::fs::read_to_string(other.join("paxon-relay.key")).unwrap(), "DK9XYZ");
}

/// A core on another computer: its files are not here; the diagnosis package is made all the
/// same.
#[test]
fn no_backup_of_a_core_on_another_computer() {
    let fonts = crate::resources::fonts();
    let dir = temp_dir("backup-remote");
    let mut r = rig(&fonts, &dir, "DL1ABC");
    *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: "pi:9453".into(),
        local: false,
        connected: true,
        generation: 0,
        program: String::new(),
        refused: false,
    });
    r.core(CoreEvent::Message { text: String::new() });
    // (its message box)
    told(&mut r);
    r.menu(main_win::BACKUP_ITEM);
    let d = r.form(backup::FORM);
    for n in [backup::MAKE, backup::RESTORE] {
        assert!(!ui::enabled(r.root(d), n), "{n}");
    }
    assert_eq!(caption(r.root(d), backup::RESTORE_NOTE), t::ELSEWHERE.text());
    r.calls.borrow_mut().save = Some(dir.join("d.zip"));
    r.click(d, backup::DIAGNOSIS);
    let text = told(&mut r);
    assert!(text.contains("d.zip"), "{text}");
    let zip = portable::fs::read(dir.join("d.zip")).unwrap();
    let files = paxon_backup::archive::unpack(&zip, 1 << 20).unwrap();
    let about = String::from_utf8_lossy(&files["about.txt"]).into_owned();
    assert!(about.contains("on another computer") && !about.contains("pi:9453"), "{about}");
}
