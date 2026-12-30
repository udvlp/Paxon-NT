//! The station database: its window, its pages and its check at the start.

use super::*;
use config::SoundEvent;
use stationdb::TextKind;

/// A station added while the connection to the core is broken: the window says that the
/// change did not reach the core (CC-16).
#[test]
fn a_change_without_the_core_is_reported() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.core.refuse.store(true, std::sync::atomic::Ordering::SeqCst);
    r.click(s, stations_win::ADD_CALLSIGN);
    let e = r.form(station_edit::FORM);
    ui::set_text(r.root(e), station_edit::CALL, "db0abc");
    r.close(e, DialogResult::Ok);
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("nicht angekommen"), "{text}");
}

#[test]
fn station_database_add_and_remove() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    assert!(!r.h.is_modal(s));
    // no station: its texts, sounds and remote commands cannot be set
    let pages = [texts::TEXT, texts::TEXT_KIND, sounds::EVENT, sounds::OWN_SOUND];
    let all = |r: &mut Rig, on: bool| pages.iter().all(|&n| ui::enabled(r.root(s), n) == on);
    assert!(all(&mut r, false));
    assert!(!ui::enabled(r.root(s), remote_cmds::COMMANDS));
    r.click(s, stations_win::ADD_CALLSIGN);
    let e = r.form(station_edit::FORM);
    ui::set_text(r.root(e), station_edit::CALL, "db0abc");
    r.close(e, DialogResult::Ok);
    assert!(r.app.stations.borrow_mut().get("DB0ABC").is_some());
    // the copy changes at once, the core's database by the command sent
    let sent = r.core.take_sent();
    assert!(sent.iter().any(|c| matches!(c,
        Command::ChangeStation { station: Some(e), base: 0, .. } if e.call == "DB0ABC")));
    let rows = r.root(s).find_list(stations_win::CALLSIGNS).unwrap().rows.clone();
    assert!(rows.iter().any(|row| row.cells[0] == "DB0ABC"));
    // a station: they can, the sound only once the station has a sound of its own
    assert!(all(&mut r, true));
    assert!(ui::enabled(r.root(s), remote_cmds::COMMANDS));
    assert!(!ui::enabled(r.root(s), sounds::SOUND_NONE));
    ui::set_text(r.root(s), stations_win::NAME, "Testdigi");
    r.click(s, stations_win::REMOVE_CALLSIGN);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::No);
    assert!(r.app.stations.borrow_mut().get("DB0ABC").is_some());
    // the name typed is kept when the dialog closes
    r.click(s, stations_win::CLOSE);
    assert_eq!(r.app.stations.borrow_mut().name("DB0ABC"), "Testdigi");
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.click(s, stations_win::REMOVE_CALLSIGN);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert!(r.app.stations.borrow_mut().get("DB0ABC").is_none());
    let sent = r.core.take_sent();
    // the name typed went to the core when the dialog closed
    assert!(sent.iter().any(|c| matches!(c,
        Command::ChangeStation { station: Some(e), base, .. } if e.name == "Testdigi" && *base != 0)));
    assert!(sent.iter().any(|c| matches!(c,
        Command::ChangeStation { call, station: None, .. } if call == "DB0ABC")));
}

#[test]
fn station_database_keys_and_new_stations() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.stations.borrow_mut().add("DB0OLD").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    // Ins in the list: a new station; an invalid callsign is reported and the dialog opens
    // again with the input
    let none = Mods::default();
    assert!(r.h.set_focus(s, stations_win::CALLSIGNS));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Insert, none)), Flow::UsedUp);
    let e = r.form(station_edit::FORM);
    ui::set_text(r.root(e), station_edit::CALL, "db0 x");
    r.close(e, DialogResult::Ok);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Ok);
    let e = r.form(station_edit::FORM);
    assert_eq!(ui::text(r.root(e), station_edit::CALL), "db0 x");
    // a blank before or after the callsign makes it invalid as well
    ui::set_text(r.root(e), station_edit::CALL, "db0old ");
    r.close(e, DialogResult::Ok);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Ok);
    let e = r.form(station_edit::FORM);
    assert_eq!(ui::text(r.root(e), station_edit::CALL), "db0old ");
    // a station of the list is selected without a message
    ui::set_text(r.root(e), station_edit::CALL, "db0old");
    r.close(e, DialogResult::Ok);
    assert!(r.h.find(msg_box::FORM).is_none());
    let lv = r.root(s).find_list(stations_win::CALLSIGNS).unwrap();
    let sel = widgets::lists::selected_row(lv).unwrap();
    assert_eq!(lv.rows[sel].cells[0], "DB0OLD");
    // Del asks before the station is removed; other keys and other controls are left alone
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Char('x'), none)), Flow::Continue);
    assert!(r.h.set_focus(s, stations_win::CALLSIGNS));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Delete, none)), Flow::UsedUp);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert!(r.app.stations.borrow_mut().get("DB0OLD").is_none());
    assert!(r.h.set_focus(s, stations_win::CLOSE));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Delete, none)), Flow::Continue);
}

/// The database opens with the station of the active channel's connection, also when it is
/// open already; a connection without a station gives the callsign of a new one.
#[test]
fn station_database_follows_the_connection() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    for i in 0..40 {
        r.app.stations.borrow_mut().add(&format!("DA0A{}", (b'A' + i % 26) as char)).ok();
        r.app.stations.borrow_mut().add(&format!("DA1A{}", (b'A' + i % 26) as char)).ok();
    }
    r.app.stations.borrow_mut().add("DB0ABC").unwrap();
    r.app.stations.borrow_mut().add("DB0XYZ").unwrap();
    r.app.stations.borrow_mut().add("DB0XYZ-8").unwrap();
    // the row selected, if the list has it in view, and the station the pages show
    let shown = |r: &mut Rig| {
        let s = r.form(stations_win::FORM);
        let lv = r.root(s).find_list(stations_win::CALLSIGNS).unwrap();
        let i = widgets::lists::selected_row(lv).unwrap();
        assert!((lv.top..lv.top + 10).contains(&i), "row {i} below {}", lv.top);
        let call = lv.rows[i].cells[0].clone();
        assert!(caption(r.root(s), stations_win::HEADER).contains(&call));
        call
    };
    // what the dialog of a new station starts with, and what of it is selected
    let offered = |r: &mut Rig| {
        let s = r.form(stations_win::FORM);
        r.click(s, stations_win::ADD_CALLSIGN);
        let e = r.form(station_edit::FORM);
        let Kind::Edit(c) = &r.root(e).find(station_edit::CALL).unwrap().kind else { panic!() };
        let all = (c.text.clone(), c.state.selection());
        r.close(e, DialogResult::Cancel);
        all
    };
    // no connection: the first station, and no callsign for a new one
    r.menu(main_win::STATIONS_ITEM);
    assert_eq!(shown(&mut r), "DA0AA");
    assert_eq!(offered(&mut r).0, "");
    // connected while the window is open: Stations selects it, and what was typed is kept
    let s = r.form(stations_win::FORM);
    ui::set_text(r.root(s), stations_win::NAME, "Anna");
    let active = r.app.model.active;
    r.connect(active, "DB0XYZ-8");
    r.menu(main_win::STATIONS_ITEM);
    assert_eq!(shown(&mut r), "DB0XYZ-8");
    assert_eq!(r.app.stations.borrow().name("DA0AA"), "Anna");
    // a station that has an entry is none to add
    assert_eq!(offered(&mut r).0, "");
    r.click(s, stations_win::CLOSE);
    // the entry without SSID stands for the others
    r.connect(active, "DB0ABC-3");
    r.menu(main_win::STATIONS_ITEM);
    assert_eq!(shown(&mut r), "DB0ABC");
    assert_eq!(offered(&mut r).0, "");
    let s = r.form(stations_win::FORM);
    r.click(s, stations_win::CLOSE);
    // no entry: the callsign for a new one, selected so that typing replaces it
    r.connect(active, "DL9XYZ-7");
    r.menu(main_win::STATIONS_ITEM);
    assert_eq!(shown(&mut r), "DA0AA");
    assert_eq!(offered(&mut r), ("DL9XYZ-7".to_string(), (0, 8)));
    // added as offered: it is selected and in view
    let s = r.form(stations_win::FORM);
    assert!(r.h.set_focus(s, stations_win::CALLSIGNS));
    r.event(s, AppEvent::KeyDown(Key::Insert, Mods::default()));
    let e = r.form(station_edit::FORM);
    r.close(e, DialogResult::Ok);
    assert_eq!(shown(&mut r), "DL9XYZ-7");
}

#[test]
fn station_database_password_list_double_click() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.stations.borrow_mut().add("DB0PW").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    // without a selection a double click adds a password
    r.event(s, AppEvent::Control(Event::DoubleClick(stations_win::PASSWORDS.into())));
    let p = r.form(station_pw::FORM);
    assert_eq!(ui::text(r.root(p), station_pw::PASSWORD), "");
    assert_eq!(r.root(p).caption(), "Passwort hinzufügen...");
    assert!(r.root(p).find(station_pw::MY_CALL).unwrap().enabled);
    // the own callsign is stored as typed, a blank included
    ui::set_text(r.root(p), station_pw::MY_CALL, "dl1test ");
    ui::set_text(r.root(p), station_pw::PASSWORD, "geheim");
    r.close(p, DialogResult::Ok);
    let stored =
        r.app.stations.borrow_mut().get("DB0PW").unwrap().passwords_sorted()[0].key.clone();
    assert_eq!(stored.my_call, "DL1TEST ");
    // with one it edits that password
    let lv = r.root(s).find_list_mut(stations_win::PASSWORDS).unwrap();
    assert_eq!(lv.rows.len(), 1);
    widgets::lists::select_row(lv, Some(0));
    r.event(s, AppEvent::Control(Event::DoubleClick(stations_win::PASSWORDS.into())));
    let p = r.form(station_pw::FORM);
    assert_eq!(ui::text(r.root(p), station_pw::PASSWORD), "geheim");
    assert_eq!(r.root(p).caption(), "Passwort bearbeiten...");
    assert!(!r.root(p).find(station_pw::MY_CALL).unwrap().enabled);
}

/// A password of Winlink is stored as one and shown again; a core of before is not offered it.
#[test]
fn station_database_winlink_password() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.stations.borrow_mut().add("OE9XFR").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    let methods = |r: &mut Rig, p| {
        let Kind::ComboBox(c) = &r.root(p).find(station_pw::METHOD).unwrap().kind else { panic!() };
        c.items.clone()
    };
    r.click(s, stations_win::ADD_PASSWORD);
    let p = r.form(station_pw::FORM);
    assert_eq!(methods(&mut r, p), ["BayCom", "MD5", "DieBox", "Winlink"]);
    ui::set_text(r.root(p), station_pw::MY_CALL, "DL1TEST");
    r.root(p).find_mut(station_pw::METHOD).unwrap().set_selected(Some(3));
    ui::set_text(r.root(p), station_pw::PASSWORD, "ABC123");
    r.close(p, DialogResult::Ok);
    let key = r.app.stations.borrow().get("OE9XFR").unwrap().passwords_sorted()[0].key.clone();
    assert_eq!(key.method, stationdb::PasswordMethod::Winlink);

    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.click(s, stations_win::ADD_PASSWORD);
    let p = r.form(station_pw::FORM);
    assert_eq!(methods(&mut r, p), ["BayCom", "MD5", "DieBox"]);
}

/// "Bearbeiten" opens the password and leaves the station database open.
#[test]
fn station_database_edit_password_button_keeps_the_window() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.stations.borrow_mut().add("DB0PW").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.event(s, AppEvent::Control(Event::DoubleClick(stations_win::PASSWORDS.into())));
    let p = r.form(station_pw::FORM);
    ui::set_text(r.root(p), station_pw::MY_CALL, "DL1TEST");
    ui::set_text(r.root(p), station_pw::PASSWORD, "geheim");
    r.close(p, DialogResult::Ok);
    let lv = r.root(s).find_list_mut(stations_win::PASSWORDS).unwrap();
    widgets::lists::select_row(lv, Some(0));
    r.event(s, AppEvent::Control(Event::Change(stations_win::PASSWORDS.into())));
    assert!(ui::enabled(r.root(s), stations_win::EDIT_PASSWORD));
    r.press(s, stations_win::EDIT_PASSWORD);
    assert!(r.h.find(stations_win::FORM).is_some(), "the station database stays open");
    let p = r.form(station_pw::FORM);
    assert_eq!(ui::text(r.root(p), station_pw::PASSWORD), "geheim");
}

#[test]
fn station_database_texts_sounds_and_remote_commands() {
    use widgets::lists;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.stations.borrow_mut().add("DB0ABC").unwrap();
    r.app.stations.borrow_mut().add("DL1XYZ").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    let change = |r: &mut Rig, n: &str| {
        r.event(s, AppEvent::Control(Event::Change(n.into())));
    };
    // the forms are on their pages, without the kinds only the settings have
    let kinds = crate::controls::items(r.root(s), texts::TEXT_KIND);
    assert_eq!(kinds.len(), 14);
    assert!(r.root(s).find(stations_win::TEXTS_PAGE).unwrap().find(texts::TEXT).is_some());
    assert!(
        r.root(s).find(stations_win::SOUNDS_PAGE).unwrap().find(sounds::OWN_SOUND).unwrap().visible
    );
    let events = crate::controls::items(r.root(s), sounds::EVENT);
    assert_eq!(events.len(), 14);
    // a station without settings: no texts of its own, the sounds and commands as set globally
    assert!(ui::checked(r.root(s), texts::DEFAULT_TEXT_FIRST));
    assert_eq!(ui::text(r.root(s), texts::TEXT), "");
    assert!(!ui::checked(r.root(s), sounds::OWN_SOUND));
    assert!(!ui::enabled(r.root(s), sounds::SOUND_NONE));
    let rows = r.root(s).find_list(remote_cmds::COMMANDS).unwrap().rows.clone();
    assert!(rows.iter().all(|row| row.check.is_inherited()));

    // a greeting of its own, the third text block after the global one
    ui::set_text(r.root(s), texts::TEXT, "Hallo %n\n");
    ui::set_checked(r.root(s), texts::DEFAULT_TEXT_FIRST, false);
    crate::controls::set_selected(r.root(s), texts::TEXT_KIND, Some(6));
    change(&mut r, texts::TEXT_KIND);
    assert_eq!(ui::text(r.root(s), texts::TEXT), "");
    ui::set_text(r.root(s), texts::TEXT, "Block 2");
    // a sound of its own for "connected (outgoing)": the PC speaker
    crate::controls::set_selected(r.root(s), sounds::EVENT, Some(1));
    change(&mut r, sounds::EVENT);
    ui::set_checked(r.root(s), sounds::OWN_SOUND, true);
    r.click(s, sounds::OWN_SOUND);
    assert!(ui::enabled(r.root(s), sounds::SOUND_NONE));
    for (n, on) in
        [(sounds::SOUND_NONE, false), (sounds::SOUND_PC_SPEAKER, true), (sounds::SOUND_WAVE, false)]
    {
        ui::set_checked(r.root(s), n, on);
    }
    r.click(s, sounds::SOUND_PC_SPEAKER);
    // remote commands: the first one denied, the second one granted
    {
        let lv = r.root(s).find_list_mut(remote_cmds::COMMANDS).unwrap();
        lv.rows[0].check = widgets::lists::RowCheck::Unchecked;
        lv.rows[1].check = widgets::lists::RowCheck::Checked;
    }
    let (first, second) = (rows[0].cells[0].clone(), rows[1].cells[0].clone());

    // the next station: the first one is stored
    {
        let lv = r.root(s).find_list_mut(stations_win::CALLSIGNS).unwrap();
        lists::select_row(lv, Some(1));
    }
    change(&mut r, stations_win::CALLSIGNS);
    {
        let db = r.app.stations.borrow_mut();
        let e = db.get("DB0ABC").unwrap();
        assert_eq!(
            e.text(TextKind::Greeting),
            stationdb::TextSetting { default_before: false, text: "Hallo %n\r".into() }
        );
        assert_eq!(
            e.text(TextKind::Key3),
            stationdb::TextSetting { default_before: true, text: "Block 2".into() }
        );
        assert!(!e.texts.contains_key(&1));
        assert_eq!(
            e.sound(SoundEvent::ConnectedOut).map(|s| s.signal),
            Some(config::Signal::PcSpeaker)
        );
        assert!(e.sound(SoundEvent::Connecting).is_none());
        assert_eq!(e.remote_command(&first), Some(false));
        assert_eq!(e.remote_command(&second), Some(true));
        assert_eq!(e.remote_commands.len(), 2);
        assert!(db.get("DL1XYZ").unwrap().texts.is_empty());
    }
    // the second station shows its own (none)
    assert_eq!(ui::text(r.root(s), texts::TEXT), "");
    assert!(!ui::checked(r.root(s), sounds::OWN_SOUND));
    // back to the first: its settings
    {
        let lv = r.root(s).find_list_mut(stations_win::CALLSIGNS).unwrap();
        lists::select_row(lv, Some(0));
    }
    change(&mut r, stations_win::CALLSIGNS);
    assert_eq!(ui::text(r.root(s), texts::TEXT), "Block 2");
    assert!(ui::checked(r.root(s), sounds::OWN_SOUND));
    assert!(ui::checked(r.root(s), sounds::SOUND_PC_SPEAKER));
    // the sound back to the global one; closed with [X] it is stored
    ui::set_checked(r.root(s), sounds::OWN_SOUND, false);
    r.click(s, sounds::OWN_SOUND);
    r.close(s, DialogResult::Cancel);
    assert!(r.h.find(stations_win::FORM).is_none());
    assert!(r.app.stations.borrow_mut().get("DB0ABC").unwrap().sounds.is_empty());
}

#[test]
fn settings_link_opens_the_station_database() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let settings = r.form(settings::FORM);
    assert!(r.root(settings).find(text_set::DATABASE_LINK).is_some());
    r.click(settings, text_set::DATABASE_LINK);
    let s = r.form(stations_win::FORM);
    assert!(!r.h.is_modal(s));
    // owned by the main window: it stays when the settings close
    r.close(settings, DialogResult::Cancel);
    assert!(r.h.find(settings::FORM).is_none());
    assert_eq!(r.h.find(stations_win::FORM), Some(s));
}

/// The core could not write the station database: a message once, not at each failure.
#[test]
fn unsaved_database_is_reported_once() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core(CoreEvent::StationsNotSaved { error: "Platte voll".into() });
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("Platte voll"), "{text}");
    r.close(msg, DialogResult::Ok);
    r.core(CoreEvent::StationsNotSaved { error: "Platte voll".into() });
    assert!(r.h.find(msg_box::FORM).is_none(), "{:?}", r.h.names());
}

/// A core of its own whose check of the station database failed: the window shows it.
#[test]
fn a_report_of_the_core_is_shown() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core(CoreEvent::Report { text: "nicht vollständig geprüft\r\rPlatte voll".into() });
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("Platte voll"), "{text}");
    // told again after the connection broke (each window hears it, K-19): not shown twice
    r.close(msg, DialogResult::Ok);
    r.core(CoreEvent::Report { text: "nicht vollständig geprüft\r\rPlatte voll".into() });
    assert!(r.h.find(msg_box::FORM).is_none(), "{:?}", r.h.names());
}

#[test]
fn station_database_sound_schemes() {
    use widgets::lists;
    let fonts = crate::resources::fonts();
    let dir = temp_dir("station-schemes");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.join("paxon.toml")));
    let sound = dir.join("Sound");
    r.app.stations.borrow_mut().add("DB0ABC").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    {
        let lv = r.root(s).find_list_mut(stations_win::CALLSIGNS).unwrap();
        lists::select_row(lv, Some(0));
    }
    r.event(s, AppEvent::Control(Event::Change(stations_win::CALLSIGNS.into())));
    // the wave button: one file, filtered
    let wav = sound.join("Default").join("Paxon Ring.wav");
    r.calls.borrow_mut().file = Some(wav.clone());
    r.click(s, sounds::WAVE_BROWSE);
    assert_eq!(
        r.calls.borrow().dialogs.last().unwrap().2,
        i18n::tr!(i18n::sounds::OPEN_DIALOG_FILTER)
    );
    assert_eq!(ui::text(r.root(s), sounds::WAVE_FILE), wav.to_string_lossy());

    // a scheme with two sounds: the station gets them as its own, the others unchecked
    let scheme = sound.join("Zwei.pxs");
    portable::fs::write(
        &scheme,
        "[Paxon Sound Scheme]\r\n01=2,\r\n06=1,\"Default\\Paxon Ring.wav\"\r\n",
    )
    .unwrap();
    r.calls.borrow_mut().file = Some(scheme);
    r.click(s, sounds::SCHEME_LOAD);
    crate::controls::set_selected(r.root(s), sounds::EVENT, Some(1));
    r.event(s, AppEvent::Control(Event::Change(sounds::EVENT.into())));
    assert!(ui::checked(r.root(s), sounds::OWN_SOUND));
    assert!(ui::checked(r.root(s), sounds::SOUND_PC_SPEAKER));

    // saved: only what the station sets
    r.calls.borrow_mut().save = Some(sound.join("Station.pxs"));
    r.click(s, sounds::SCHEME_SAVE);
    let saved = portable::fs::read_to_string(sound.join("Station.pxs")).unwrap();
    assert_eq!(saved, "[Paxon Sound Scheme]\n01=2,\n06=1,\"Default\\Paxon Ring.wav\"\n");

    r.click(s, stations_win::CLOSE);
    {
        let db = r.app.stations.borrow_mut();
        let e = db.get("DB0ABC").unwrap();
        assert_eq!(
            e.sound(SoundEvent::ConnectedOut).map(|x| x.signal),
            Some(config::Signal::PcSpeaker)
        );
        assert_eq!(
            e.sound(SoundEvent::Ring).map(|x| (x.signal, x.wav_file.clone())),
            Some((config::Signal::Wave, wav.to_string_lossy().into_owned()))
        );
        assert_eq!(e.sounds.len(), 2);
    }
    std::mem::drop(r);
    let _ = portable::fs::remove_dir_all(&dir);
}

/// The station database: "Firewall" shows the global setting when unchecked and the
/// station's own again when checked; F2 in the list and a failed removal beep.
#[test]
fn station_database_firewall_and_beeps() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.config.general.incoming_connects = config::IncomingConnect::Busy;
    r.app.stations.borrow_mut().add("DB0FW").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    let combo = |r: &mut Rig| r.root(s).find(stations_win::INCOMING).unwrap().selected();
    // no own setting: the global one (Busy)
    assert_eq!(combo(&mut r), Some(2));
    ui::set_checked(r.root(s), stations_win::FIREWALL, true);
    r.click(s, stations_win::FIREWALL);
    assert_eq!(combo(&mut r), Some(2));
    r.root(s).find_mut(stations_win::INCOMING).unwrap().set_selected(Some(1));
    ui::set_checked(r.root(s), stations_win::FIREWALL, false);
    r.click(s, stations_win::FIREWALL);
    assert_eq!(combo(&mut r), Some(2));
    // checked again: the choice made before
    ui::set_checked(r.root(s), stations_win::FIREWALL, true);
    r.click(s, stations_win::FIREWALL);
    assert_eq!(combo(&mut r), Some(1));
    // F2 in the list: no renaming, a beep
    assert!(r.h.set_focus(s, stations_win::CALLSIGNS));
    let lv = r.root(s).find_list_mut(stations_win::CALLSIGNS).unwrap();
    widgets::lists::select_row(lv, Some(0));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::F(2), Mods::default())), Flow::UsedUp);
    assert_eq!(r.calls.borrow().beeps, 1);
    // removed meanwhile elsewhere: the removal fails with a beep
    r.click(s, stations_win::REMOVE_CALLSIGN);
    let msg = r.form(msg_box::FORM);
    r.core(CoreEvent::Station { call: "DB0FW".into(), station: None });
    assert!(r.app.station("DB0FW").is_none());
    r.close(msg, DialogResult::Yes);
    assert_eq!(r.calls.borrow().beeps, 2);
}

/// The hint over a callsign in a console looks the station up in the program's copy of the
/// station database, as the core fills and changes it.
#[test]
fn console_text_hint_uses_the_database_of_its_program() {
    use widgets::console::Hints;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let hints = crate::app::actions::ConsoleHints(r.app.stations.clone());
    // the stations the core tells at its start
    let one = stationdb::Entry { name: "One".into(), ..stationdb::Entry::new("DB0ONE") };
    r.core(CoreEvent::Stations { stations: vec![one] });
    assert_eq!(hints.word("db0one").as_deref(), Some("DB0ONE\rOne"));
    assert_eq!(hints.word("DB0TWO-3"), None);
    r.app.stations.borrow_mut().add("DB0TWO").unwrap().name = "Two".into();
    assert_eq!(hints.word("DB0TWO-3").as_deref(), Some("DB0TWO\rTwo"));
}

/// Two changes of this window, the echo of the first comes after the second: the copy keeps
/// the second; the change of another window is taken (CC-20).
#[test]
fn the_echo_of_an_earlier_change_does_not_take_back_a_later_one() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.click(s, stations_win::ADD_CALLSIGN);
    let e = r.form(station_edit::FORM);
    ui::set_text(r.root(e), station_edit::CALL, "db0abc");
    r.close(e, DialogResult::Ok);
    let first = r.app.station("DB0ABC").unwrap();
    ui::set_text(r.root(s), stations_win::NAME, "Testdigi");
    r.click(s, stations_win::CLOSE);
    assert_eq!(r.app.station("DB0ABC").unwrap().name, "Testdigi");
    let second = r.app.station("DB0ABC").unwrap();
    r.core(CoreEvent::Station { call: "DB0ABC".into(), station: Some(first) });
    assert_eq!(r.app.station("DB0ABC").unwrap().name, "Testdigi");
    r.core(CoreEvent::Station { call: "DB0ABC".into(), station: Some(second) });
    assert_eq!(r.app.station("DB0ABC").unwrap().name, "Testdigi");
    let mut other = r.app.station("DB0ABC").unwrap();
    other.name = "Anders".into();
    r.core(CoreEvent::Station { call: "DB0ABC".into(), station: Some(other) });
    assert_eq!(r.app.station("DB0ABC").unwrap().name, "Anders");
}

/// A change of this window came too late: the station as the core has it, and a message.
#[test]
fn a_refused_station_change_is_told() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let mut now = paxcore::Station::new("DB0ABC");
    now.name = "Aus dem anderen Fenster".into();
    r.core(CoreEvent::StationRefused {
        request: paxcore::RequestId::default(),
        call: "DB0ABC".into(),
        station: Some(now),
    });
    assert_eq!(r.app.station("DB0ABC").unwrap().name, "Aus dem anderen Fenster");
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("DB0ABC"), "{text}");
}

/// The language of the texts to a station: "Like Paxon" first, then the languages by name; a
/// core of before does not know it.
#[test]
fn station_database_language() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.stations.borrow_mut().add("DL1ABC").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    let items = ui::list_items(r.root(s), stations_win::LANGUAGE);
    let names =
        ["Deutsch", "English", "Español", "Français", "Italiano", "Nederlands", "Português"];
    assert_eq!(items[0], "Wie Paxon");
    assert_eq!(items[1..], names);
    let combo = |r: &mut Rig, s| r.root(s).find(stations_win::LANGUAGE).unwrap().clone();
    assert_eq!((combo(&mut r, s).selected(), combo(&mut r, s).enabled), (Some(0), true));
    r.root(s).find_mut(stations_win::LANGUAGE).unwrap().set_selected(Some(2));
    r.click(s, stations_win::CLOSE);
    assert_eq!(r.app.stations.borrow().get("DL1ABC").unwrap().language, "EN");
    // a language of a later version stays while no other is chosen
    r.app.stations.borrow_mut().update("DL1ABC", |e| e.language = "XX".into());
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    assert_eq!((combo(&mut r, s).selected(), combo(&mut r, s).enabled), (Some(0), false));
    r.click(s, stations_win::CLOSE);
    assert_eq!(r.app.stations.borrow().get("DL1ABC").unwrap().language, "XX");
}

/// The type chosen goes to the core at once, without the other fields; closed, the dialog
/// sends it no second time.
#[test]
fn station_database_type_counts_at_once() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.stations.borrow_mut().add("DB0ABC").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.core.take_sent();
    let changes = |r: &mut Rig| -> Vec<paxcore::Station> {
        let sent = r.core.take_sent().into_iter();
        sent.filter_map(|c| match c {
            Command::ChangeStation { station, .. } => station,
            _ => None,
        })
        .collect()
    };
    ui::set_text(r.root(s), stations_win::NAME, "Testdigi");
    let i = paxcore::StationType::ALL.iter().position(|t| *t == paxcore::StationType::Convers);
    r.root(s).find_mut(stations_win::STATION_TYPE).unwrap().set_selected(i);
    r.event(s, AppEvent::Control(Event::Change(stations_win::STATION_TYPE.into())));
    let sent = changes(&mut r);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!((sent[0].station_type, sent[0].name.as_str()), (paxcore::StationType::Convers, ""));
    r.click(s, stations_win::CLOSE);
    let sent = changes(&mut r);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].name, "Testdigi");
    assert_eq!(sent[0].station_type, paxcore::StationType::Convers);
}

/// Another window changes the texts, sounds and remote commands of the station shown: closed
/// here, the dialog gives back only what was changed in it.
#[test]
fn a_station_changed_elsewhere_while_shown_keeps_that() {
    use config::Signal;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let text = |s: &str| stationdb::TextSetting { default_before: false, text: s.into() };
    let commands = services::remote::command_list();
    let mut e = paxcore::Station::new("DB0ABC");
    e.set_text(TextKind::Greeting, text("Hallo"));
    e.set_remote_command(&commands[0], true);
    r.core(CoreEvent::Stations { stations: vec![e.clone()] });
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.core.take_sent();
    // meanwhile, in another window
    e.set_text(TextKind::Greeting, text("Moin"));
    e.set_remote_command(&commands[0], false);
    e.set_remote_command(&commands[1], true);
    let sound = stationdb::SoundSetting {
        signal: Signal::PcSpeaker,
        wav_file: String::new(),
        announcement: config::Announcement::Undefined,
    };
    let event = SoundEvent::ALL[0];
    e.set_sound(event, sound);
    r.core(CoreEvent::Station { call: "DB0ABC".into(), station: Some(e.clone()) });
    // a command of its own changed here
    let lv = r.root(s).find_list_mut(remote_cmds::COMMANDS).unwrap();
    lv.rows[2].check = widgets::lists::RowCheck::Unchecked;
    r.click(s, stations_win::CLOSE);
    e.set_remote_command(&commands[2], false);
    assert_eq!(r.app.station("DB0ABC").unwrap(), e);
    // nothing changed here: nothing is sent
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.core.take_sent();
    e.set_text(TextKind::Greeting, text("Servus"));
    r.core(CoreEvent::Station { call: "DB0ABC".into(), station: Some(e.clone()) });
    r.click(s, stations_win::CLOSE);
    let sent = r.core.take_sent();
    assert!(!sent.iter().any(|c| matches!(c, Command::ChangeStation { .. })), "{sent:?}");
    assert_eq!(r.app.station("DB0ABC").unwrap(), e);
}
