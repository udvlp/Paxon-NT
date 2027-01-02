//! The settings dialog and writing the settings.

use super::*;

/// The window writes its own files at once; a change of the core's settings goes to the core,
/// which writes them.
#[test]
fn changed_settings_are_written_at_once() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paxon.toml");
    let client = config::client_path(&path);
    let mut r = Rig::with(&fonts, config::Config::default(), Some(path.clone()));
    r.app.persist();
    assert!(client.is_file(), "the window's settings of the start");
    assert!(!path.exists(), "the core's settings are the core's");
    // the settings of the start are no change, also before the core has told its own
    let main = r.main;
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none(), "{:?}", r.h.names());
    let put = |r: &mut Rig| {
        r.core
            .take_sent()
            .into_iter()
            .filter(|c| matches!(c, Command::PutCoreSettings { .. }))
            .count()
    };
    put(&mut r);
    let before = portable::fs::metadata(&client).unwrap().modified().unwrap();
    // nothing changed: not written again
    r.app.persist();
    assert_eq!(portable::fs::metadata(&client).unwrap().modified().unwrap(), before);
    assert_eq!(put(&mut r), 0);
    // a change of the window's is in its file right away, not only at the end
    r.app.config.general.splash_screen = !r.app.config.general.splash_screen;
    r.app.persist();
    let loaded = config::Config::load(&path).unwrap();
    assert_eq!(loaded.general.splash_screen, r.app.config.general.splash_screen);
    assert_eq!(put(&mut r), 0);
    // one of the core's goes to the core, once the core has told its settings (CC-3)
    let told = r.app.config.settings_toml().unwrap();
    r.core(CoreEvent::CoreSettings {
        request: paxcore::RequestId(1),
        settings: told,
        device_numbers: None,
        folders: None,
    });
    put(&mut r);
    r.app.config.general.local_echo = !r.app.config.general.local_echo;
    r.app.persist();
    assert_eq!(put(&mut r), 1);
}

/// A band in the main window asks whether to look for new versions, until it is answered or
/// the settings say it; no dialog.
#[test]
fn a_band_asks_whether_to_look_for_new_versions() {
    use crate::app::updates::Updates;
    let fonts = crate::resources::fonts();
    let start = |ask: bool| {
        let mut r = Rig::new(&fonts);
        r.app.ui.updates = Updates::new(ask, false);
        let main = r.main;
        r.event(main, AppEvent::Wake);
        assert!(r.h.find(msg_box::FORM).is_none());
        r
    };
    let shown = |r: &mut Rig| {
        let main = r.main;
        r.root(main).find(main_win::UPDATE_BAND).unwrap().visible
    };
    assert!(!shown(&mut start(false)));
    for (button, answer) in [(main_win::UPDATE_BAND_YES, true), (main_win::UPDATE_BAND_NO, false)] {
        let mut r = start(true);
        assert!(shown(&mut r));
        assert_eq!(r.app.config.general.update_check, None);
        let main = r.main;
        let height = |r: &mut Rig| r.root(main).find(main_win::OUTPUT).unwrap().rect.h;
        let before = height(&mut r);
        r.click(main, button);
        assert_eq!(r.app.config.general.update_check, Some(answer));
        assert!(!shown(&mut r));
        assert!(height(&mut r) > before, "the console takes the room");
        r.event(main, AppEvent::Wake);
        assert!(!shown(&mut r));
    }
    // set in the settings: nothing to ask any more; left as it is, the band stays
    let mut r = start(true);
    let main = r.main;
    for on in [false, true] {
        r.click(main, main_win::SETTINGS);
        let s = r.form(settings::FORM);
        ui::set_checked(r.root(s), crate::forms::extended::id::UPDATE_CHECK, on);
        r.press(s, settings::OK);
        assert_eq!(shown(&mut r), !on);
    }
}

#[test]
fn settings_choose_folders_sounds_and_schemes() {
    use i18n::{sounds as S, tr};
    let fonts = crate::resources::fonts();
    let dir = temp_dir("schemes");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.join("paxon.toml")));
    let sound = dir.join("Sound");
    // the supplied schemes next to the default sounds
    assert!(sound.join("Default Wave.pxs").is_file());
    assert!(sound.join("Default").join("Paxon Ring.wav").is_file());
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    // the texts, remote commands and sounds forms are on their pages once: a second, empty copy
    // would cover the filled one
    fn count(c: &widgets::Control, name: &str) -> usize {
        usize::from(c.name == name) + c.children.iter().map(|k| count(k, name)).sum::<usize>()
    }
    for name in [texts::TEXT, remote_cmds::COMMANDS, sounds::EVENT] {
        assert_eq!(count(r.root(s), name), 1, "{name}");
    }

    // Dateien: the folder dialog starts at the edit's folder and fills it in
    ui::set_text(r.root(s), files::RECEIVE_FOLDER, &dir.to_string_lossy());
    let chosen = dir.join("Empfang");
    r.calls.borrow_mut().folder = Some(chosen.clone());
    r.click(s, files::RECEIVE_BROWSE);
    assert_eq!(
        r.calls.borrow().dialogs.last().cloned(),
        Some((
            tr!(i18n::files::FOLDER_FOR_DOWNLOADED_FILES).to_string(),
            dir.clone(),
            String::new()
        ))
    );
    assert_eq!(ui::text(r.root(s), files::RECEIVE_FOLDER), chosen.to_string_lossy());
    // cancelled: the edit stays
    r.calls.borrow_mut().folder = None;
    r.click(s, files::REMOTE_BROWSE);
    assert_eq!(
        r.calls.borrow().dialogs.last().unwrap().0,
        tr!(i18n::files::FOLDER_FOR_REMOTE_FILES)
    );
    // (it shows the default folder, as the core works it out: in the data folder where the
    // user has no documents)
    let remote = crate::state::Folders::new(&config::Files::default(), Some(&dir)).remote;
    assert_eq!(ui::text(r.root(s), files::REMOTE_FOLDER), remote.to_string_lossy());

    // Klänge: one wave file, filtered, from the folder of the sounds
    let change = |r: &mut Rig, n: &str| {
        r.event(s, AppEvent::Control(Event::Change(n.into())));
    };
    crate::controls::set_selected(r.root(s), sounds::EVENT, Some(1));
    change(&mut r, sounds::EVENT);
    let wav = sound.join("Default").join("Paxon Ring.wav");
    r.calls.borrow_mut().file = Some(wav.clone());
    r.click(s, sounds::WAVE_BROWSE);
    assert_eq!(
        r.calls.borrow().dialogs.last().cloned(),
        Some((
            tr!(S::OPEN_DIALOG_TITLE).to_string(),
            sound.clone(),
            tr!(S::OPEN_DIALOG_FILTER).to_string()
        ))
    );
    assert_eq!(ui::text(r.root(s), sounds::WAVE_FILE), wav.to_string_lossy());

    // a supplied scheme loaded: the PC speaker everywhere it sounds
    r.calls.borrow_mut().file = Some(sound.join("Default PC-Speaker.pxs"));
    r.click(s, sounds::SCHEME_LOAD);
    assert_eq!(
        r.calls.borrow().dialogs.last().cloned(),
        Some((
            tr!(S::LOAD_DIALOG_TITLE).to_string(),
            sound.clone(),
            tr!(S::LOAD_SAVE_DIALOG_FILTER).to_string()
        ))
    );
    assert!(ui::checked(r.root(s), sounds::SOUND_PC_SPEAKER));
    crate::controls::set_selected(r.root(s), sounds::EVENT, Some(3));
    change(&mut r, sounds::EVENT);
    assert!(ui::checked(r.root(s), sounds::SOUND_NONE));

    // the default wave scheme loaded and saved under a name of its own: the paths relative
    r.calls.borrow_mut().file = Some(sound.join("Default Wave.pxs"));
    r.click(s, sounds::SCHEME_LOAD);
    assert!(ui::checked(r.root(s), sounds::SOUND_NONE));
    crate::controls::set_selected(r.root(s), sounds::EVENT, Some(6));
    change(&mut r, sounds::EVENT);
    assert!(ui::checked(r.root(s), sounds::SOUND_WAVE));
    assert_eq!(ui::text(r.root(s), sounds::WAVE_FILE), wav.to_string_lossy());
    r.calls.borrow_mut().save = Some(sound.join("Meins"));
    r.click(s, sounds::SCHEME_SAVE);
    assert_eq!(
        r.calls.borrow().dialogs.last().cloned(),
        Some((
            tr!(S::SAVE_DIALOG_TITLE).to_string(),
            sound.clone(),
            tr!(S::LOAD_SAVE_DIALOG_FILTER).to_string()
        ))
    );
    let saved = portable::fs::read_to_string(sound.join("Meins.pxs")).unwrap();
    assert!(
        saved.starts_with(
            "[Paxon Sound Scheme]\n00=0,\n01=1,\"Default\\Paxon Connected (outgoing).wav\"\n"
        ),
        "{saved}"
    );
    assert!(saved.contains("06=1,\"Default\\Paxon Ring.wav\"\n"), "{saved}");
    assert_eq!(saved.lines().count(), 21, "{saved}");

    // OK: the settings take the scheme
    r.close(s, DialogResult::Ok);
    let ring = &r.app.config.sounds[&config::SoundEvent::Ring];
    assert_eq!(ring.signal, config::Signal::Wave);
    assert_eq!(ring.wav_file, wav.to_string_lossy());
    assert_eq!(r.app.config.sounds[&config::SoundEvent::ConnectedOut].signal, config::Signal::Wave);
    // ... and so do the extensions, through the core
    let sent = r.core.take_sent();
    let ext = sent.iter().rev().find_map(|c| match c {
        Command::ExtensionSettings { settings: s } => Some(s),
        _ => None,
    });
    assert_eq!(ext.map(|s| &s.sounds), Some(&r.app.config.sounds));
    std::mem::drop(r);
    let _ = portable::fs::remove_dir_all(&dir);
}

#[test]
fn settings_that_cannot_be_written_are_reported_once() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    // a folder where the window's file should be
    let path = dir.path().join("paxon.toml");
    portable::fs::create_dir(config::client_state_path(&path)).unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(path));
    let main = r.main;
    r.app.persist();
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).map(|l| l.caption().to_string());
    assert!(text.is_some_and(|t| t.contains("Einstellungen") && t.contains("paxon.toml")));
    r.close(msg, DialogResult::Ok);
    // the next change fails as well: no second message
    r.app.config.general.splash_screen = !r.app.config.general.splash_screen;
    r.app.persist();
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none(), "{:?}", r.h.names());
}

/// A settings page shown for the first time focuses its first control; the buttons of the
/// device page leave the focus on the device list.
#[test]
fn settings_pages_and_device_buttons_focus() {
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let tnc = config::TncSettings { port: "COM98".into(), ..Default::default() };
    config.devices = vec![config::Device::new(config::DeviceKind::Kiss(tnc))];
    let mut r = Rig::with(&fonts, config, None);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    let page_name =
        |r: &mut Rig, i: usize| r.root(s).find(settings::PAGES).unwrap().children[i].name.clone();
    let show = |r: &mut Rig, page: &str| {
        r.root(s).find_mut(settings::PAGES).unwrap().set_active_page(page);
        r.event(s, AppEvent::Control(Event::Change(settings::PAGES.into())));
    };
    let devices = page_name(&mut r, crate::settings_form::PAGE_DEVICES);
    show(&mut r, &devices);
    let first = crate::dialogs::first_tab_stop(r.root(s), &devices).unwrap();
    assert!(r.root(s).find(&first).unwrap().ui.focused, "{first}");
    // the general page was shown at the start: the focus stays where it is
    let general = page_name(&mut r, 0);
    show(&mut r, &general);
    let first_general = crate::dialogs::first_tab_stop(r.root(s), &general).unwrap();
    assert!(!r.root(s).find(&first_general).unwrap().ui.focused);
    show(&mut r, &devices);
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    assert!(r.h.set_focus(s, dev::ADD));
    r.click(s, dev::DOWN);
    assert!(r.root(s).find(dev::DEVICE_LIST).unwrap().ui.focused);
}

/// Opening the settings asks the core which devices its computer has; the device dialogs
/// list what it told.
#[test]
fn device_dialogs_list_the_hardware_of_the_core() {
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let tnc = config::TncSettings { port: "COM98".into(), ..Default::default() };
    config.devices = vec![config::Device::new(config::DeviceKind::Kiss(tnc))];
    let mut r = Rig::with(&fonts, config, None);
    let main = r.main;
    r.core.take_sent();
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    assert!(r.core.take_sent().iter().any(|c| matches!(c, Command::ListHardware { .. })));
    let ports = vec!["COM3".to_string(), "COM7".to_string()];
    let hardware = paxcore::Hardware { serial_ports: ports.clone(), ..Default::default() };
    r.core(CoreEvent::Hardware { request: paxcore::RequestId::default(), hardware });
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    r.click(s, dev::PROPERTIES);
    let d = r.form(crate::forms::tnc_device::id::FORM);
    let items = ui::list_items(r.root(d), crate::forms::tnc_device::id::PORT);
    assert_eq!(items, ports);
}

/// The sound cards, the chips for the PTT and the AATiS modems follow what is plugged in while a
/// dialog lists them, from a core of before as well; what was chosen stays, also unplugged.
#[test]
fn the_sound_cards_follow_while_a_device_dialog_is_open() {
    use crate::forms::{soundmodem_device::id as modem, tnc_device::id as tnc};
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let soundmodem = config::SoundmodemSettings {
        input: "Card A".into(),
        ptt: config::PttMethod::Cm108,
        ..Default::default()
    };
    config.devices = vec![
        config::Device::new(config::DeviceKind::Soundmodem(soundmodem)),
        config::Device::new(config::DeviceKind::Aatis(Default::default())),
    ];
    let mut r = Rig::with(&fonts, config, None);
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    let main = r.main;
    let names = |v: &[&str]| v.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    let asked = |r: &mut Rig| {
        r.event(main, AppEvent::Wake);
        let sent = r.core.take_sent();
        sent.iter().filter(|c| matches!(c, Command::ListHardware { .. })).count()
    };
    let told = |r: &mut Rig, cards: &[&str], modems: &[&str]| {
        let hardware = paxcore::Hardware {
            sound_inputs: names(cards),
            sound_outputs: names(cards),
            cm108: names(cards),
            modems: names(modems),
            ..Default::default()
        };
        r.core(CoreEvent::Hardware { request: paxcore::RequestId::default(), hardware });
    };
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    assert_eq!(asked(&mut r), 1, "when the settings open");
    told(&mut r, &["Card A"], &[]);
    assert_eq!(asked(&mut r), 0, "no dialog lists them");
    let open = |r: &mut Rig, row: usize, form: &str| {
        let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
        widgets::lists::select_row(lv, Some(row));
        r.click(s, dev::PROPERTIES);
        r.form(form)
    };

    let d = open(&mut r, 0, modem::FORM);
    assert_eq!(asked(&mut r), 1);
    assert_eq!(asked(&mut r), 0, "not before the answer");
    told(&mut r, &["Card A", "Card B"], &[]);
    assert_eq!(ui::list_items(r.root(d), modem::INPUT)[1..], ["Card A", "Card B"]);
    assert_eq!(ui::list_items(r.root(d), modem::PTT_PORT), ["Card A", "Card B"]);
    assert_eq!(r.root(d).find(modem::INPUT).unwrap().selected(), Some(1));
    assert_eq!(r.root(d).find(modem::OUTPUT).unwrap().selected(), Some(0));
    r.root(d).find_mut(modem::OUTPUT).unwrap().set_selected(Some(2));
    told(&mut r, &["Card C"], &[]);
    assert_eq!(ui::list_items(r.root(d), modem::INPUT)[1..], ["Card C", "Card A"]);
    assert_eq!(r.root(d).find(modem::INPUT).unwrap().selected(), Some(2));
    assert_eq!(ui::list_items(r.root(d), modem::OUTPUT)[1..], ["Card C", "Card B"]);
    assert_eq!(r.root(d).find(modem::OUTPUT).unwrap().selected(), Some(2));
    r.close(d, DialogResult::Cancel);
    assert_eq!(asked(&mut r), 0);

    let d = open(&mut r, 1, tnc::FORM);
    assert_eq!(asked(&mut r), 1);
    told(&mut r, &[], &["AS296"]);
    assert_eq!(ui::list_items(r.root(d), tnc::PORT), ["AS296"]);
}

/// The list of the serial ports follows what is plugged in while the dialog of a device is
/// open; what the user typed or chose stays. The core is asked only while a dialog lists them,
/// and one of before not at all.
#[test]
fn the_serial_ports_follow_while_a_device_dialog_is_open() {
    use crate::forms::{hostmode_device::id as host, tnc_device::id as tnc};
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let kiss = config::TncSettings { port: "/dev/ttyUSB9".into(), ..Default::default() };
    let hostmode =
        config::HostmodeSerialSettings { port: "/dev/ttyUSB0".into(), ..Default::default() };
    config.devices = vec![
        config::Device::new(config::DeviceKind::Kiss(kiss)),
        config::Device::new(config::DeviceKind::HostmodeSerial(hostmode)),
    ];
    let mut r = Rig::with(&fonts, config, None);
    let main = r.main;
    let names = |v: &[&str]| v.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    let asked = |r: &mut Rig| {
        r.event(main, AppEvent::Wake);
        let sent = r.core.take_sent();
        sent.iter().filter(|c| matches!(c, Command::SerialPorts { .. })).count()
    };
    let told = |r: &mut Rig, v: &[&str]| {
        let request = paxcore::RequestId::default();
        r.core(CoreEvent::SerialPorts { request, ports: names(v) });
    };
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    let hardware = paxcore::Hardware {
        serial_ports: names(&["/dev/ttyUSB0"]),
        system: "linux".into(),
        ..Default::default()
    };
    r.core(CoreEvent::Hardware { request: paxcore::RequestId::default(), hardware });
    assert_eq!(asked(&mut r), 0, "no dialog lists them");
    let open = |r: &mut Rig, row: usize, form: &str| {
        let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
        widgets::lists::select_row(lv, Some(row));
        r.click(s, dev::PROPERTIES);
        r.form(form)
    };

    let d = open(&mut r, 0, tnc::FORM);
    assert_eq!(asked(&mut r), 1);
    assert_eq!(asked(&mut r), 0, "not before the answer");
    ui::set_text(r.root(d), tnc::PORT, "/dev/ttyU");
    told(&mut r, &["/dev/ttyUSB0", "/dev/ttyUSB1"]);
    assert_eq!(ui::list_items(r.root(d), tnc::PORT), ["/dev/ttyUSB0", "/dev/ttyUSB1"]);
    assert_eq!(ui::text(r.root(d), tnc::PORT), "/dev/ttyU");
    r.close(d, DialogResult::Cancel);
    assert_eq!(asked(&mut r), 0);

    // the port chosen stays, also when it is unplugged
    let d = open(&mut r, 1, host::FORM);
    assert_eq!(ui::list_items(r.root(d), host::PORT), ["/dev/ttyUSB0", "/dev/ttyUSB1"]);
    r.root(d).find_mut(host::PORT).unwrap().set_selected(Some(1));
    told(&mut r, &["/dev/ttyACM0", "/dev/ttyUSB0"]);
    assert_eq!(ui::list_items(r.root(d), host::PORT), ["/dev/ttyACM0", "/dev/ttyUSB0"]);
    assert_eq!(ui::text(r.root(d), host::PORT), "/dev/ttyUSB1");
    r.close(d, DialogResult::Cancel);
    assert_eq!(asked(&mut r), 1, "once for the dialog of the hostmode TNC");

    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    open(&mut r, 0, tnc::FORM);
    assert_eq!(asked(&mut r), 0, "a core of before");
}

/// The dialog opens as large as it was, closed with OK or not, and no smaller than its pages.
#[test]
fn the_settings_keep_their_size() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let open = |r: &mut Rig| {
        r.click(main, main_win::SETTINGS);
        let s = r.form(settings::FORM);
        let pages = r.root(s).find(settings::PAGES).unwrap().rect;
        (s, pages, r.root(s).window().unwrap().outer_size)
    };
    let (mut s, first, _) = open(&mut r);
    let mut before = first;
    for (size, close) in [((900, 600), settings::CANCEL), ((1000, 700), settings::OK)] {
        r.root(s).set_outer_size(size.0, size.1, &fonts);
        r.press(s, close);
        let (again, pages, now) = open(&mut r);
        assert_eq!(now, Some(size));
        assert!(pages.w > before.w && pages.h > before.h, "{pages:?} {before:?}");
        (s, before) = (again, pages);
    }
    r.press(s, settings::CANCEL);
    let kept = &mut r.app.config.run.windows.settings;
    (kept.width, kept.height) = (Some(100), Some(100));
    let (_, pages, _) = open(&mut r);
    assert!(pages.w >= first.w && pages.h >= first.h, "{pages:?} {first:?}");
}

/// Another language takes effect at once: the main window's menus and status bar and the
/// open settings dialog show it, and what the user did in the dialog stays.
#[test]
fn another_language_at_once() {
    use i18n::Language::{English, French, German};
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let inspector_title = |lang| {
        use i18n::form::link_inspector as t;
        let channel = t::CHANNEL.text_in(lang).replace("{}", "1");
        format!("{} - {channel}", t::TITLE.text_in(lang))
    };
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    let ds = r.form(link_inspector::FORM);
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    // the user's changes: a page, a typed value, a choice, the window's place
    r.root(s).find_mut(settings::PAGES).unwrap().set_active_page(settings::TEXTS_PAGE);
    let folder = temp_dir("language").to_string_lossy().into_owned();
    ui::set_text(r.root(s), files::RECEIVE_FOLDER, &folder);
    r.root(s).find_mut(general::INCOMING).unwrap().set_selected(Some(2));
    let placed = widgets::widget::Placement::Saved { x: 40, y: 50, scale: None };
    r.root(s).window_mut().unwrap().placement = placed;
    let greeting = ui::text(r.root(s), texts::TEXT);
    assert_eq!(i18n::language(), German);
    for (row, lang) in [(1, English), (3, French), (0, German), (1, English)] {
        r.menu(main_win::LANGUAGE_ITEM);
        let l = r.form(languages::FORM);
        let list = r.root(l).find_list_mut(languages::LANGUAGE_LIST).unwrap();
        widgets::lists::select_row(list, Some(row));
        r.close(l, DialogResult::Ok);
        let open = [main_win::FORM, link_inspector::FORM, settings::FORM];
        assert_eq!(r.h.names(), open, "no restart dialog");
        assert_eq!(i18n::language(), lang);
        // the main window
        let item = |r: &mut Rig, name: &str| r.root(main).find_item(name).unwrap().caption.clone();
        assert_eq!(item(&mut r, main_win::FILE_MENU), i18n::form::main::FILE_MENU.text_in(lang));
        assert_eq!(item(&mut r, main_win::LANGUAGE_ITEM), i18n::form::main::LANGUAGE.text_in(lang));
        assert_eq!(
            r.panel(0),
            crate::status_text::StatusText::text(paxcore::ConnStatus::Disconnected)
        );
        // a window beside it
        assert_eq!(r.root(ds).caption(), inspector_title(lang));
        // the dialog: the form's texts and those the program filled in
        assert_eq!(r.root(s).caption(), i18n::form::settings::TITLE.text_in(lang));
        let label = r.root(s).find(general::CHANNELS_LABEL).unwrap().caption().to_string();
        assert_eq!(label, i18n::form::general::CHANNELS_LABEL.text_in(lang));
        let incoming = ui::list_items(r.root(s), general::INCOMING);
        assert_eq!(incoming[2], i18n::my_calls::INCOMING_CONNECT_BUSY.text_in(lang));
        let kinds = ui::list_items(r.root(s), texts::TEXT_KIND);
        assert_eq!(kinds, crate::settings_form::text_kind_names());
        // what the user did
        let root = r.root(s);
        assert_eq!(root.find(settings::PAGES).unwrap().active_page_name(), settings::TEXTS_PAGE);
        assert_eq!(ui::text(root, files::RECEIVE_FOLDER), folder);
        assert_eq!(root.find(general::INCOMING).unwrap().selected(), Some(2));
        assert_eq!(root.window().unwrap().placement, placed);
        // the program's greeting shown when the dialog opened stays the program's (CF-2)
        assert_eq!(ui::text(root, texts::TEXT), greeting);
    }
    // forms opened now come in the language
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    assert!(r.h.find(link_inspector::FORM).is_none());
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    let ds = r.form(link_inspector::FORM);
    assert_eq!(r.root(ds).caption(), inspector_title(English));
    // OK keeps the greeting the program's: it follows the language
    r.press(s, settings::OK);
    assert_eq!(r.app.config.texts.greeting, None);
    assert_eq!(r.app.config.files.receive, folder);
}

/// Another window has changed the settings of the core: this one takes them over at once,
/// with the channels and the ports of the devices as the core has them, and does not give
/// them back.
#[test]
fn settings_changed_by_another_window_are_taken_over() {
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    config.devices = vec![config::Device::new(config::DeviceKind::Kiss(Default::default()))];
    let mut r = Rig::with(&fonts, config, None);
    assert_eq!(r.app.model.channel_count(), 4);
    let mut other = r.app.config.clone();
    other.general.channels = 6;
    other.general.local_echo = !other.general.local_echo;
    // a device added before the one there, which the core has as port 0
    other.devices.insert(0, config::Device::new(config::DeviceKind::Kiss(Default::default())));
    r.core.take_sent();
    r.core(CoreEvent::CoreSettingsChanged {
        settings: other.settings_toml().unwrap(),
        device_numbers: Some(vec![Some(PortId(1)), Some(PortId(0))]),
    });
    assert_eq!(r.app.config.general.channels, 6);
    // the channels are those the core tells it runs with
    assert_eq!(r.app.model.channel_count(), 4);
    r.core(CoreEvent::Channels { count: 6 });
    assert_eq!(r.app.model.channel_count(), 6);
    let main = r.main;
    assert!(r.root(main).find(&crate::app::console_name(6)).is_some());
    assert_eq!(r.app.config.general.local_echo, other.general.local_echo);
    assert_eq!(r.app.config.devices.len(), 2);
    assert_eq!(r.app.model.ports.devices, [PortId(1), PortId(0)]);
    assert_eq!(r.app.model.ports.next, PortId(2));
    // the window's own settings stay
    assert_eq!(r.app.config.display, other.display);
    r.app.persist();
    assert!(
        !r.core.take_sent().iter().any(|c| matches!(c, Command::PutCoreSettings { .. })),
        "given back"
    );
}

/// Another window has changed the number of channels, and the core tells it before the
/// settings: it is no change of this window, whose old settings would come before the new ones
/// of the other, which the core then refused.
#[test]
fn the_cores_channels_are_no_change_of_the_settings() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(path));
    r.core(CoreEvent::CoreSettings {
        request: paxcore::RequestId(1),
        settings: r.app.config.settings_toml().unwrap(),
        device_numbers: None,
        folders: None,
    });
    r.app.persist();
    r.core.take_sent();
    r.core(CoreEvent::Channels { count: 10 });
    assert_eq!(r.app.model.channel_count(), 10);
    r.app.persist();
    let sent = r.core.take_sent();
    assert!(!sent.iter().any(|c| matches!(c, Command::PutCoreSettings { .. })), "{sent:?}");
}

/// The core refused a change of this window (another had changed the settings first): a
/// message names who, and the core's settings apply.
#[test]
fn a_refused_change_is_told_and_the_cores_settings_apply() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let mut theirs = r.app.config.clone();
    theirs.general.channels = 5;
    // the core runs with the change until it is refused
    r.app.config.general.channels = 10;
    r.core(CoreEvent::Channels { count: 10 });
    r.core.take_sent();
    r.core(CoreEvent::CoreSettingsRefused {
        by: "laptop".into(),
        settings: theirs.settings_toml().unwrap(),
        device_numbers: None,
    });
    // it is given the settings that apply, and the window has its channels until it answers:
    // with others than the core, the same settings again would change nothing (OE9MKV: ten
    // channels in the settings, eight in the window)
    assert_eq!(r.app.config.general.channels, 5);
    assert_eq!(r.app.model.channel_count(), 10);
    let channels = |c: &Command| match c {
        Command::Settings { settings } => Some(settings.channels),
        _ => None,
    };
    assert_eq!(r.core.take_sent().iter().filter_map(channels).collect::<Vec<_>>(), [5]);
    r.core(CoreEvent::Channels { count: 5 });
    assert_eq!(r.app.model.channel_count(), 5);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("„laptop“"), "{text}");
}

/// A window on a core of its own gives a change of the core's settings to the core only once
/// the core has told them, made from the core's text (CC-3, CC-18); before, it says so.
#[test]
fn the_cores_settings_change_only_from_those_the_core_told() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.path().join("paxon.toml")));
    *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: "pi:9453".into(),
        local: false,
        connected: true,
        generation: 0,
        program: crate::version::RELEASE.into(),
        refused: false,
    });
    r.core.take_sent();
    let puts = |r: &mut Rig| {
        r.core
            .take_sent()
            .into_iter()
            .filter_map(|c| match c {
                Command::PutCoreSettings { settings, base } => Some((settings, base)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    // the start written, then a change before the core has told its settings: nothing goes
    // to the core, a message says why
    r.app.persist();
    r.app.config.general.channels = 7;
    r.app.persist();
    assert!(puts(&mut r).is_empty(), "sent without the core's settings");
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Ok);
    // told (with a field this window does not know): made from the core's own text
    let mut theirs = config::Config::default();
    theirs.general.channels = 5;
    let told = format!("{}\n[later]\nfield = 1\n", theirs.settings_toml().unwrap());
    r.core(CoreEvent::CoreSettings {
        request: paxcore::RequestId(1),
        settings: told.clone(),
        device_numbers: None,
        folders: None,
    });
    assert_eq!(r.app.config.general.channels, 5);
    r.app.config.general.channels = 6;
    r.app.persist();
    let sent = puts(&mut r);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1, Some(config::revision(&told)));
    // the next one from what this window sent
    r.app.config.general.channels = 8;
    r.app.persist();
    let next = puts(&mut r);
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].1, Some(config::revision(&sent[0].0)));
}

/// The settings dialog is open while another window changes the core's settings: OK takes
/// over what the user changed in the dialog, and keeps the other change (CC-21).
#[test]
fn the_settings_dialog_keeps_a_change_made_meanwhile() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    let folder = temp_dir("meanwhile").to_string_lossy().into_owned();
    ui::set_text(r.root(s), files::RECEIVE_FOLDER, &folder);
    // meanwhile, from another window
    r.app.config.general.channels = 5;
    r.press(s, settings::OK);
    assert_eq!(r.app.config.files.receive, folder);
    assert_eq!(r.app.config.general.channels, 5);
}

/// An AXUDP partner.
fn partner(host: &str) -> config::Device {
    let settings = config::AxudpSettings { host: host.into(), ..Default::default() };
    config::Device::new(config::DeviceKind::Axudp(settings))
}

/// The core tells that another window has made `devices` of the devices, on these ports.
fn devices_told(r: &mut Rig, devices: Vec<config::Device>, ports: &[u32]) {
    let mut theirs = r.app.config.clone();
    theirs.devices = devices;
    r.core(CoreEvent::CoreSettingsChanged {
        settings: theirs.settings_toml().unwrap(),
        device_numbers: Some(ports.iter().map(|&p| Some(PortId(p))).collect()),
    });
}

/// The settings with the devices `hosts`, open on page `page`; what was sent is taken.
fn open_with<'a>(fonts: &'a Fonts, hosts: &[&str], page: &str) -> (Rig<'a>, FormId) {
    let config = config::Config {
        devices: hosts.iter().map(|h| partner(h)).collect(),
        ..config::Config::default()
    };
    let mut r = Rig::with(fonts, config, None);
    for p in 0..hosts.len() as u32 {
        port_status(&mut r, p, paxcore::DeviceStatus::Ready);
    }
    let s = open_page(&mut r, page);
    (r, s)
}

fn open_page(r: &mut Rig, page: &str) -> FormId {
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    r.root(s).find_mut(settings::PAGES).unwrap().set_active_page(page);
    r.event(s, AppEvent::Control(Event::Change(settings::PAGES.into())));
    r.core.take_sent();
    s
}

fn port_status(r: &mut Rig, port: u32, status: paxcore::DeviceStatus) {
    r.core(CoreEvent::PortStatus { port: PortId(port), status, detail: String::new(), info: None });
}

/// The commands about ports sent since the last call, and the hosts of the devices now.
fn port_commands(r: &Rig) -> (Vec<Command>, Vec<String>) {
    let of_ports = |c: &Command| {
        matches!(
            c,
            Command::AddPort { .. }
                | Command::RemovePort { .. }
                | Command::SetKeepalive { .. }
                | Command::DeviceNumbers { .. }
        )
    };
    let host = |d: &config::Device| match &d.kind {
        config::DeviceKind::Axudp(a) => a.host.clone(),
        k => panic!("{k:?}"),
    };
    let sent = r.core.take_sent().into_iter().filter(of_ports).collect();
    (sent, r.app.config.devices.iter().map(host).collect())
}

fn numbers(ports: &[u32]) -> Command {
    Command::DeviceNumbers { numbers: ports.iter().map(|&p| Some(PortId(p))).collect() }
}

fn started(port: u32, host: &str) -> Command {
    Command::AddPort { port: PortId(port), device: partner(host).kind, saved: vec![] }
}

/// Another window has added a device while the settings are open on another page: OK leaves
/// the devices and their ports alone, also the next number.
#[test]
fn the_settings_leave_the_ports_of_another_window_alone() {
    let fonts = crate::resources::fonts();
    let (mut r, s) = open_with(&fonts, &["a", "b"], settings::GENERAL_PAGE);
    devices_told(&mut r, vec![partner("a"), partner("b"), partner("c")], &[0, 1, 2]);
    r.press(s, settings::OK);
    assert_eq!(port_commands(&r), (vec![], vec!["a".into(), "b".into(), "c".into()]));
    assert_eq!(r.app.model.ports.devices, [PortId(0), PortId(1), PortId(2)]);
    assert_eq!(r.app.model.ports.next, PortId(3));
}

/// A sysop of PaxNet has a port on trial: the window knows it only by its state, which goes with
/// the next settings it is not in and comes again once it is kept. The port is
/// left alone here, and a device added gets one behind it.
#[test]
fn a_port_on_trial_is_none_of_the_window() {
    let fonts = crate::resources::fonts();
    let (mut r, s) = open_with(&fonts, &["a", "b"], settings::DEVICES_PAGE);
    port_status(&mut r, 1002, paxcore::DeviceStatus::Ready);
    devices_told(&mut r, vec![partner("a"), partner("b")], &[0, 1]);
    assert!(!r.app.model.ports.states.contains_key(&PortId(1002)));
    // kept: the settings and the state, in either order
    port_status(&mut r, 1002, paxcore::DeviceStatus::Ready);
    devices_told(&mut r, vec![partner("a"), partner("b"), partner("c")], &[0, 1, 1002]);
    assert!(r.app.model.ports.states.contains_key(&PortId(1002)));
    assert_eq!(r.app.model.ports.next, PortId(1003));
    r.press(s, settings::OK);
    let hosts = vec!["a".into(), "b".into(), "c".into()];
    assert_eq!(port_commands(&r), (vec![numbers(&[0, 1, 1002])], hosts));
    // one the sysop has taken away
    port_status(&mut r, 0, paxcore::DeviceStatus::Inactive);
    devices_told(&mut r, vec![partner("b"), partner("c")], &[1, 1002]);
    assert!(!r.app.model.ports.states.contains_key(&PortId(0)));
    assert_eq!(r.app.model.ports.devices, [PortId(1), PortId(1002)]);
}

/// The devices' page was open and another window has removed a device before one that is not
/// ready: that one starts again on its own port, not the one that has its place now.
#[test]
fn a_device_that_failed_starts_again_on_its_own_port() {
    let fonts = crate::resources::fonts();
    let (mut r, s) = open_with(&fonts, &["a", "b", "c"], settings::DEVICES_PAGE);
    port_status(&mut r, 1, paxcore::DeviceStatus::Error);
    devices_told(&mut r, vec![partner("b"), partner("c")], &[1, 2]);
    r.press(s, settings::OK);
    let expected = vec![numbers(&[1, 2]), Command::RemovePort { port: PortId(1) }, started(1, "b")];
    assert_eq!(port_commands(&r), (expected, vec!["b".into(), "c".into()]));
}

/// A device removed in the settings, while another window adds one, takes another out and
/// changes a third: all of it applies, and the page, which stays open, shows the devices as
/// they are now.
#[test]
fn devices_changed_in_two_windows() {
    let fonts = crate::resources::fonts();
    let (mut r, s) = open_with(&fonts, &["a", "b", "c", "d"], settings::DEVICES_PAGE);
    let hosts = |r: &mut Rig| {
        let list = r.root(s).find_list(dev::DEVICE_LIST).unwrap();
        list.rows.iter().map(|row| row.cells[1].clone()).collect::<Vec<_>>()
    };
    let before = hosts(&mut r);
    assert_eq!(before.len(), 4);
    // the first one is selected
    r.click(s, dev::REMOVE);
    let ask = r.form(msg_box::FORM);
    r.close(ask, DialogResult::Yes);
    devices_told(
        &mut r,
        vec![partner("a"), partner("changed"), partner("d"), partner("new")],
        &[0, 1, 3, 4],
    );
    r.click(s, settings::APPLY);
    let expected = vec![numbers(&[1, 3, 4]), Command::RemovePort { port: PortId(0) }];
    let rest = vec!["changed".to_string(), "d".into(), "new".into()];
    assert_eq!(port_commands(&r), (expected, rest));
    assert_eq!(r.app.model.ports.next, PortId(5));
    let after = hosts(&mut r);
    assert_eq!(after.len(), 3, "{after:?}");
    assert!(after[0].contains("changed") && after[2].contains("new"), "{after:?}");
    // applied again there is nothing left to do
    r.click(s, settings::APPLY);
    assert_eq!(port_commands(&r).0, [numbers(&[1, 3, 4])]);
}

/// The core refuses the settings with which this window has removed a device, which has ended
/// already: it starts again, and the device another window has added meanwhile keeps its port.
#[test]
fn a_refused_change_of_the_devices_is_taken_back() {
    let fonts = crate::resources::fonts();
    let (mut r, s) = open_with(&fonts, &["a", "b"], settings::DEVICES_PAGE);
    r.click(s, dev::REMOVE);
    let ask = r.form(msg_box::FORM);
    r.close(ask, DialogResult::Yes);
    r.press(s, settings::OK);
    let removed = vec![numbers(&[1]), Command::RemovePort { port: PortId(0) }];
    assert_eq!(port_commands(&r), (removed, vec!["b".into()]));
    // both events come at once; the numbers in the second are those of this window
    let mut theirs = r.app.config.clone();
    theirs.devices = vec![partner("a"), partner("b"), partner("c")];
    let settings = theirs.settings_toml().unwrap();
    r.core.push(CoreEvent::CoreSettingsChanged {
        settings: settings.clone(),
        device_numbers: Some([0, 1, 2].map(|p| Some(PortId(p))).to_vec()),
    });
    r.core(CoreEvent::CoreSettingsRefused {
        by: "laptop".into(),
        settings: settings.clone(),
        device_numbers: Some(vec![Some(PortId(1))]),
    });
    let hosts = vec!["a".to_string(), "b".into(), "c".into()];
    assert_eq!(port_commands(&r), (vec![numbers(&[0, 1, 2]), started(0, "a")], hosts.clone()));
    assert_eq!(r.app.model.ports.devices, [PortId(0), PortId(1), PortId(2)]);
    // another one refused later has nothing to do with the devices
    r.core(CoreEvent::CoreSettingsRefused {
        by: "laptop".into(),
        settings,
        device_numbers: Some([0, 1, 2].map(|p| Some(PortId(p))).to_vec()),
    });
    assert_eq!(port_commands(&r), (vec![], hosts));
}

/// This window and another one have added a device at the same time, both on the next port: the
/// core has the other one in its settings, and that one runs on the port again.
#[test]
fn a_new_device_on_the_port_of_another_window_gives_way() {
    let fonts = crate::resources::fonts();
    let (mut r, _) = open_with(&fonts, &["a"], settings::DEVICES_PAGE);
    let mut theirs = r.app.config.clone();
    theirs.devices.push(partner("theirs"));
    add_partner(&mut r, 1, "mine");
    assert_eq!(port_commands(&r).1, ["a", "mine"]);
    r.core(CoreEvent::CoreSettingsRefused {
        by: "laptop".into(),
        settings: theirs.settings_toml().unwrap(),
        device_numbers: Some([0, 1].map(|p| Some(PortId(p))).to_vec()),
    });
    let sent =
        vec![numbers(&[0, 1]), Command::RemovePort { port: PortId(1) }, started(1, "theirs")];
    assert_eq!(port_commands(&r), (sent, vec!["a".into(), "theirs".into()]));
}

/// The device `host` added on the port `port`, as the settings dialog does it.
fn add_partner(r: &mut Rig, port: u32, host: &str) {
    let before = r.app.config.devices.clone();
    r.app.config.devices.push(partner(host));
    change_devices(
        r,
        before,
        vec![crate::device_page::DeviceOp::Start { port: PortId(port), index: port as usize }],
    );
}

/// The devices of the settings, until now `before`, applied with `ops`.
fn change_devices(
    r: &mut Rig,
    before: Vec<config::Device>,
    ops: Vec<crate::device_page::DeviceOp>,
) {
    let ctx = r.app.model.ports.device_context(r.app.core.as_ref());
    let known = r.app.model.ports.devices.iter().copied().zip(before.iter().cloned());
    let known: Vec<_> = known.collect();
    let mut next = ctx.next_port;
    let now = r.app.config.devices.clone();
    let on_ports = now.into_iter().map(|d| {
        let port = known.iter().find(|(_, k)| k.kind == d.kind).map(|(p, _)| *p);
        let port = port.unwrap_or_else(|| {
            next.0 += 1;
            PortId(next.0 - 1)
        });
        (port, d)
    });
    let on_ports: Vec<_> = on_ports.collect();
    let mut page = crate::device_page::DevicePage::new(&before, ctx);
    page.take_back(on_ports);
    r.app.devices_applied(&page, ops, before);
}

/// Two changes of the devices one after the other, the first refused and with it the second:
/// both are taken back at once. The refusal of the second, which comes later, is none of a
/// change made since.
#[test]
fn two_changes_of_the_devices_refused_in_a_row() {
    use crate::device_page::DeviceOp;
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let hosts = ["a", "b", "c"].map(partner).to_vec();
    let config = config::Config { devices: hosts, ..Default::default() };
    let mut r = Rig::with(&fonts, config.clone(), Some(dir.path().join("paxon.toml")));
    let ports = Some([0, 1, 2].map(|p| Some(PortId(p))).to_vec());
    r.core(CoreEvent::CoreSettings {
        request: paxcore::RequestId(0),
        settings: config.settings_toml().unwrap(),
        device_numbers: ports.clone(),
        folders: None,
    });
    r.app.persist();
    for p in 0..3 {
        port_status(&mut r, p, paxcore::DeviceStatus::Ready);
    }
    for port in [0, 1] {
        let before = r.app.config.devices.clone();
        r.app.config.devices.remove(0);
        change_devices(&mut r, before, vec![DeviceOp::Remove { port: PortId(port) }]);
        r.app.persist();
    }
    assert_eq!(port_commands(&r).1, ["c"]);
    let mut theirs = config;
    theirs.general.channels = 5;
    let refused = CoreEvent::CoreSettingsRefused {
        by: "laptop".into(),
        settings: theirs.settings_toml().unwrap(),
        device_numbers: ports,
    };
    r.core(refused.clone());
    let sent = vec![numbers(&[0, 1, 2]), started(0, "a"), started(1, "b")];
    let hosts = vec!["a".to_string(), "b".into(), "c".into()];
    assert_eq!(port_commands(&r), (sent, hosts.clone()));
    // the ports go to the core with the settings that apply again
    r.app.persist();
    let sent = r.core.take_sent();
    let base = Some(config::revision(&theirs.settings_toml().unwrap()));
    assert!(
        sent.iter().any(|c| matches!(c, Command::PutCoreSettings { base: b, .. } if *b == base)),
        "{sent:?}"
    );
    // a change made since stays with the second refusal
    r.app.config.general.channels = 9;
    r.core(refused);
    assert_eq!(port_commands(&r), (vec![], hosts));
    assert_eq!(r.app.config.general.channels, 9);
}

/// The same for a device added: it ends again.
#[test]
fn a_refused_new_device_ends() {
    let fonts = crate::resources::fonts();
    let (mut r, s) = open_with(&fonts, &["a"], settings::DEVICES_PAGE);
    let before = r.app.config.clone();
    r.click(s, dev::ADD);
    let add = r.form(crate::forms::add_device::id::FORM);
    let axudp = crate::device_page::DeviceClass::ALL
        .iter()
        .filter(|c| **c != crate::device_page::DeviceClass::Paxon)
        .position(|c| *c == crate::device_page::DeviceClass::Axudp)
        .unwrap();
    crate::device_page::select_class(r.root(add), axudp);
    r.close(add, DialogResult::Ok);
    let d = r.form(crate::forms::axudp_device::id::FORM);
    r.close(d, DialogResult::Cancel);
    r.press(s, settings::OK);
    assert_eq!(port_commands(&r).1.len(), 2);
    // (another change of the other window told in the same go)
    r.core.push(CoreEvent::CoreSettingsRefused {
        by: "laptop".into(),
        settings: before.settings_toml().unwrap(),
        device_numbers: Some([0, 1].map(|p| Some(PortId(p))).to_vec()),
    });
    let mut theirs = before;
    theirs.general.channels = 7;
    r.core(CoreEvent::CoreSettingsChanged {
        settings: theirs.settings_toml().unwrap(),
        device_numbers: Some([0, 1].map(|p| Some(PortId(p))).to_vec()),
    });
    let ended = vec![numbers(&[0]), Command::RemovePort { port: PortId(1) }];
    assert_eq!(port_commands(&r), (ended, vec!["a".into()]));
}

/// The core has taken this window's change of the devices, another window then changed one of
/// them: a change refused after that has nothing to do with the devices, no port starts again.
#[test]
fn a_change_of_the_devices_that_was_taken_stays() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let config = config::Config { devices: vec![partner("a"), partner("b")], ..Default::default() };
    let mut r = Rig::with(&fonts, config.clone(), Some(dir.path().join("paxon.toml")));
    let told = |c: &config::Config, request, ports: &[u32]| CoreEvent::CoreSettings {
        request,
        settings: c.settings_toml().unwrap(),
        device_numbers: Some(ports.iter().map(|&p| Some(PortId(p))).collect()),
        folders: None,
    };
    r.core(told(&config, paxcore::RequestId(0), &[0, 1]));
    r.app.persist();
    for p in 0..2 {
        port_status(&mut r, p, paxcore::DeviceStatus::Ready);
    }
    let s = open_page(&mut r, settings::DEVICES_PAGE);
    r.click(s, dev::REMOVE);
    let ask = r.form(msg_box::FORM);
    r.close(ask, DialogResult::Yes);
    r.press(s, settings::OK);
    r.app.persist();
    // the question behind the change: answered without a refusal, it is taken
    let sent = r.core.take_sent();
    let put = sent.iter().position(|c| matches!(c, Command::PutCoreSettings { .. })).unwrap();
    let asked = sent[put..].iter().find_map(|c| match c {
        Command::CoreSettings { request } => Some(*request),
        _ => None,
    });
    let taken = r.app.config.clone();
    // (what was changed here since the question stays)
    r.app.config.general.channels = 9;
    r.core(told(&taken, asked.expect("asked"), &[1]));
    assert_eq!(r.app.config.general.channels, 9);
    devices_told(&mut r, vec![partner("changed")], &[1]);
    r.core.take_sent();
    let settings = r.app.config.settings_toml().unwrap();
    r.core(CoreEvent::CoreSettingsRefused {
        by: "laptop".into(),
        settings,
        device_numbers: Some(vec![Some(PortId(1))]),
    });
    assert_eq!(port_commands(&r), (vec![], vec!["changed".into()]));
}
