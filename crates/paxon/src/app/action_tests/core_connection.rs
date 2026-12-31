//! The core switcher: Add another computer (a core on another computer, also from an access
//! line pasted in or on the clipboard, tried before it is added), the cores of its list,
//! Manage (and its Change access).

use super::*;
use crate::app::fake_core::FakeCore;
use crate::forms::core_connection::id as conn;
use crate::forms::core_favorites::id as favs;
use crate::link::{CoreChoice, Favorites};

const CORE: &str = "6m3jrlmhm7cphmsmkvyib7j4se";

/// A fake core, of this computer (`local`) or on another one at `address`.
fn fake_core(local: bool, address: &str) -> FakeCore {
    let core = FakeCore::default();
    *core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: address.into(),
        local,
        connected: true,
        generation: 0,
        program: String::new(),
        refused: false,
    });
    core
}

/// Waits until the change of core under way is done (its link is made on a thread).
fn switched(r: &mut Rig) {
    let main = r.main;
    for _ in 0..500 {
        r.event(main, AppEvent::Wake);
        if r.app.switching.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no change of core");
}

/// Waits until the try of Add another computer (Change access) under way has its answer.
fn tried(r: &mut Rig) {
    let main = r.main;
    for _ in 0..500 {
        r.event(main, AppEvent::Wake);
        if !r.app.core_trying() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no answer of the try");
}

/// Types the core at `address` with key `key` into the fields of dialog `d`.
fn type_core(r: &mut Rig, d: FormId, address: &str, key: &str) {
    ui::set_text(r.root(d), conn::ADDRESS, address);
    ui::set_text(r.root(d), conn::NAME, "laptop");
    ui::set_text(r.root(d), conn::KEY, key);
    r.event(d, AppEvent::Control(Event::Change(conn::KEY.into())));
}

/// Add another computer: the core at `address`, short name "Pi", OK (tried with success).
fn choose_remote(r: &mut Rig, address: &str) {
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    ui::set_text(r.root(d), conn::SHORT_NAME, "Pi");
    type_core(r, d, address, &"ab".repeat(32));
    assert!(ui::enabled(r.root(d), conn::OK));
    r.press(d, conn::OK);
    tried(r);
}

/// The note of dialog `d`.
fn note(r: &mut Rig, d: FormId) -> String {
    r.root(d).find(conn::NOTE).unwrap().caption().to_string()
}

/// Whether control `name` of dialog `d` is shown.
fn shown_in(r: &mut Rig, d: FormId, name: &str) -> bool {
    r.root(d).find(name).unwrap().visible
}

/// The core switcher, this computer.
fn choose_local(r: &mut Rig) {
    r.menu(main_win::CORE_LOCAL_ITEM);
}

/// The name right of the core's symbol in the menu bar.
fn core_label(r: &mut Rig) -> String {
    let main = r.main;
    r.root(main).find_item(main_win::CORE_MENU).unwrap().caption.clone()
}

/// The text of the input line of channel `no`.
fn input_text(r: &mut Rig, no: usize) -> String {
    let main = r.main;
    r.root(main).find(&input_name(no)).unwrap().input_line().unwrap().text().to_string()
}

/// Writes `text` ahead in the input line of channel `no`, into its file as after any event.
fn write_ahead(r: &mut Rig, no: usize, text: &str) {
    let main = r.main;
    let il = r.root(main).find_mut(&input_name(no)).unwrap().input_line_mut().unwrap();
    il.restore(text, &[]);
    let app = &mut r.app;
    r.h.event(main, AppEvent::Wake, &mut |cx, _| {
        app.save_input_lines(cx);
        Flow::Continue
    });
}

/// The connect dialog is open when the window goes over to another core: the channel it has
/// reserved is one of the core before, the new one may keep it for another window.
#[test]
fn a_channel_reserved_is_not_freed_on_another_core() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings));
    let reserves = |core: &FakeCore| {
        let sent = core.take_sent().into_iter();
        sent.filter(|c| matches!(c, Command::Reserve { .. })).collect::<Vec<_>>()
    };
    let main = r.main;
    r.click(main, main_win::CONNECT);
    let d = r.form(crate::forms::connect::id::FORM);
    assert_eq!(reserves(&r.core).len(), 1);
    let new = fake_core(false, "pi:7040");
    r.calls.borrow_mut().next_core = Some(new.clone());
    choose_remote(&mut r, "pi:7040");
    switched(&mut r);
    assert_ne!(r.h.find(crate::forms::connect::id::FORM), Some(d), "closed");
    assert_eq!(reserves(&new), []);
}

/// The connect dialog offers the last connects over the core the window runs on: each core has
/// its own.
#[test]
fn every_core_has_its_own_last_connects() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    let go = |r: &mut Rig, local: bool| {
        r.calls.borrow_mut().next_core = Some(fake_core(local, "pi:7040"));
        if local {
            choose_local(r)
        } else {
            choose_remote(r, "pi:7040")
        }
        switched(r);
    };
    let offered = |r: &mut Rig| {
        let main = r.main;
        r.app.model.active = 1;
        r.click(main, main_win::CONNECT);
        let d = r.form(crate::forms::connect::id::FORM);
        let call = r.root(d).find(crate::forms::connect::id::CALL).unwrap().text().to_string();
        r.close(d, DialogResult::Cancel);
        call
    };
    go(&mut r, false);
    r.app.remember("DG1FAZ", "DB0XYZ", "", false);
    go(&mut r, true);
    assert_eq!(offered(&mut r), "");
    r.app.remember("DG1FAZ", "DB0ABC", "", false);
    go(&mut r, false);
    assert_eq!(offered(&mut r), "DB0XYZ");
    go(&mut r, true);
    assert_eq!(offered(&mut r), "DB0ABC");
    // and after a new start
    r.app.persist();
    let mut h = config::Config::load(&settings).unwrap().run.history;
    assert_eq!((h.core.as_deref(), h.stations[0].call.as_str()), (Some(""), "DB0ABC"));
    h.go_to_core("pi:7040");
    assert_eq!(h.stations[0].call, "DB0XYZ");
}

/// OK in Add another computer takes the window to the other core at once, and this computer
/// in the switcher back, without a new start: it leaves the old core, asks the new one for its
/// state, and the input lines show what was written ahead for each core. The other computer is
/// in the switcher with its short name.
#[test]
fn the_window_goes_over_to_another_core_and_back() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    let local = r.core.clone();
    write_ahead(&mut r, 1, "lokal");
    local.take_sent();

    let remote = fake_core(false, "pi:7040");
    r.calls.borrow_mut().next_core = Some(remote.clone());
    choose_remote(&mut r, "pi:7040");
    switched(&mut r);
    assert!(CoreChoice::load(&settings).remote);
    assert_eq!(Favorites::load(&settings).cores[0].label, "Pi");
    assert_eq!(core_label(&mut r), "Pi");
    let main = r.main;
    let files = r.root(main).find_item(main_win::CORE_FILES_ITEM).unwrap().clone();
    assert!(files.visible && files.caption.contains("Pi"), "{files:?}");
    assert!(r.root(main).find_item(main_win::REMOTE_ACCESS_ITEM).unwrap().visible);
    // the settings say whose they are
    r.click(main, main_win::SETTINGS);
    let s = r.form(crate::forms::settings::id::FORM);
    assert_eq!(r.root(s).window().unwrap().caption, "Einstellungen – Pi");
    r.close(s, DialogResult::Cancel);
    assert!(local.take_sent().contains(&Command::Shutdown { keep_links: false }), "left");
    let sent = remote.take_sent();
    assert!(sent.iter().any(|c| matches!(c, Command::Snapshot { .. })), "{sent:?}");
    assert!(sent.iter().any(|c| matches!(c, Command::CoreSettings { .. })), "{sent:?}");
    assert!(sent.iter().any(|c| matches!(c, Command::JournalPage { .. })), "{sent:?}");
    assert_eq!(input_text(&mut r, 1), "", "the local core's text stays with it");
    write_ahead(&mut r, 1, "fern");
    let buffers = dir.path().join("Text Buffers");
    let kept = |p: std::path::PathBuf| portable::fs::read_to_string(p).unwrap_or_default();
    assert!(kept(buffers.join("Remote").join("pi_7040").join("Input01.txt")).contains("fern"));
    assert!(kept(buffers.join("Input01.txt")).contains("lokal"));

    let again = fake_core(true, "127.0.0.1:7040");
    r.calls.borrow_mut().next_core = Some(again.clone());
    choose_local(&mut r);
    switched(&mut r);
    assert!(remote.take_sent().contains(&Command::Shutdown { keep_links: false }));
    assert!(again.take_sent().iter().any(|c| matches!(c, Command::Snapshot { .. })));
    assert_eq!(input_text(&mut r, 1), "lokal\n");
    let c = CoreChoice::load(&settings);
    assert!(!c.remote);
    assert_eq!(c.address, "pi:7040", "the other computer's data is kept");
    let this = format!("{} (lokal)", crate::link::computer_name());
    assert_eq!(core_label(&mut r), super::super::core_switcher::short(&this));
    assert!(!r.root(main).find_item(main_win::CORE_FILES_ITEM).unwrap().visible);
    // the core it runs on already: nothing to change
    choose_local(&mut r);
    assert!(r.app.switching.is_none());
    // the other computer from the switcher's list
    let pi = fake_core(false, "pi:7040");
    r.calls.borrow_mut().next_core = Some(pi.clone());
    r.menu(&format!("{}0", main_win::FAVORITE_ITEM));
    switched(&mut r);
    assert!(pi.take_sent().iter().any(|c| matches!(c, Command::Snapshot { .. })));
    assert!(CoreChoice::load(&settings).remote);
    let item = r.root(main).find_item(&format!("{}0", main_win::FAVORITE_ITEM)).unwrap();
    assert!(item.checked && item.caption == "Pi");
}

/// The core on another computer tells the state of its devices before its settings, which the
/// window does not know yet: they are ready in the settings dialog all the same, and OK, also
/// with the device page looked at, starts none of them again (their connections would end).
/// The folders shown are those of the core's computer.
#[test]
fn a_change_of_core_keeps_the_state_of_its_devices_and_shows_its_folders() {
    use crate::forms::files::id as files;
    use crate::forms::settings::id as settings;
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paxon.toml");
    // no device on this computer
    let mut r = Rig::with(&fonts, config::Config::default(), Some(path));
    let mac = fake_core(false, "mac:7040");
    r.calls.borrow_mut().next_core = Some(mac.clone());
    choose_remote(&mut r, "mac:7040");
    switched(&mut r);
    r.core = mac.clone();

    let mut theirs = config::Config::default();
    let kiss = || config::Device::new(config::DeviceKind::Kiss(Default::default()));
    theirs.devices = vec![kiss(), kiss()];
    theirs.devices[1].disabled = true;
    let port = |n, status| paxcore::PortSnapshot {
        port: PortId(n),
        status,
        detail: String::new(),
        info: None,
        radio: None,
    };
    let ready = paxcore::DeviceStatus::Ready;
    let snapshot =
        paxcore::Snapshot { ports: vec![port(0, ready), port(7, ready)], ..Default::default() };
    r.core(CoreEvent::Snapshot { request: paxcore::RequestId(1), snapshot: Box::new(snapshot) });
    r.core(CoreEvent::CoreSettings {
        request: paxcore::RequestId(2),
        settings: theirs.settings_toml().unwrap(),
        device_numbers: None,
        folders: Some(paxcore::DefaultFolders {
            receive: "/Users/ulf/Downloads".into(),
            remote: "/Users/ulf/Documents/Paxon".into(),
        }),
    });
    let states: Vec<_> = r.app.model.ports.states.keys().copied().collect();
    assert_eq!(states, [PortId(0)], "that of no device of the settings is gone");

    let restarts = |core: &FakeCore| {
        let sent = core.take_sent();
        sent.iter()
            .filter(|c| matches!(c, Command::RemovePort { .. } | Command::AddPort { .. }))
            .count()
    };
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    let shown = |r: &mut Rig, name: &str| r.root(s).find(name).unwrap().text().to_string();
    assert_eq!(shown(&mut r, files::RECEIVE_FOLDER), "/Users/ulf/Downloads");
    assert_eq!(shown(&mut r, files::REMOTE_FOLDER), "/Users/ulf/Documents/Paxon");
    // the device page looked at, another folder there, other rows
    r.root(s).find_mut(settings::PAGES).unwrap().set_active_page(settings::DEVICES_PAGE);
    r.event(s, AppEvent::Control(Event::Change(settings::PAGES.into())));
    assert!(r.root(s).find(crate::device_page::LIST).is_some());
    ui::set_text(r.root(s), files::RECEIVE_FOLDER, "/Volumes/Funk");
    mac.take_sent();
    r.press(s, settings::OK);
    assert_eq!(restarts(&mac), 0, "no device starts again");
    assert_eq!(r.app.config.files.receive, "/Volumes/Funk");
    assert_eq!(r.app.config.files.remote, "", "the default stays the default");

    // a device another window adds tells its state before the settings come
    r.core(CoreEvent::PortStatus {
        port: PortId(2),
        status: ready,
        detail: String::new(),
        info: None,
    });
    theirs.devices.push(kiss());
    r.core(CoreEvent::CoreSettingsChanged {
        settings: theirs.settings_toml().unwrap(),
        device_numbers: None,
    });
    assert_eq!(r.app.model.ports.view(PortId(2)).status, Some(ready));
}

/// The core switcher is the menu bar's last menu, at its right end left of the ports' symbol,
/// once the window has a core: its list starts with this computer's core.
#[test]
fn the_core_switcher_is_in_the_menu_bar() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.path().join("paxon.toml")));
    let main = r.main;
    *r.core.link.lock().unwrap() = fake_core(true, "127.0.0.1:7040").link.lock().unwrap().clone();
    r.event(main, AppEvent::Wake);
    let bar = r.root(main).bar(main_win::MENU_BAR).unwrap();
    let names: Vec<&str> = bar.items.iter().rev().take(2).map(|i| i.name.as_str()).collect();
    assert_eq!(names, [main_win::PORTS_ITEM, main_win::CORE_MENU]);
    let last = bar.items.iter().find(|i| i.name == main_win::CORE_MENU).unwrap();
    assert!(last.visible && last.right && last.submenu.is_some());
    assert!(last.mark.is_some_and(|m| m.drop_down));
    assert!(!last.caption.is_empty());
    let local = r.root(main).find_item(main_win::CORE_LOCAL_ITEM).unwrap();
    assert!(local.checked && !local.caption.is_empty());
}

/// How the core runs, as it tells it, is the switcher's hint, a line each, and not in its list;
/// a connection lost says so, and what the core told before is gone.
#[test]
fn the_switcher_tells_how_the_core_runs() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.path().join("paxon.toml")));
    let main = r.main;
    let mut link = fake_core(true, "127.0.0.1:7040").link.lock().unwrap().clone().unwrap();
    link.program = "4.0.4040".into();
    *r.core.link.lock().unwrap() = Some(link.clone());
    r.event(main, AppEvent::Wake);
    r.core(CoreEvent::CoreState {
        run: paxcore::CoreRun::Background,
        up: 7200,
        clients: 2,
        reach: Some(paxcore::Reach::default()),
        relay: None,
    });
    let head = |r: &mut Rig| -> Vec<String> {
        let menu = r.root(main).find_item(main_win::CORE_MENU).unwrap();
        menu.hint.split('\n').map(str::to_string).collect()
    };
    let lines = head(&mut r);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].ends_with(" · Paxon NT 4.0.4040"), "{lines:?}");
    assert_eq!(lines[1], "läuft im Hintergrund · seit 2 Stunden · 2 Fenster");
    assert_eq!(lines[2], "nur von diesem Rechner erreichbar");
    // the list starts with the local item, once
    let menu = r.root(main).find_item(main_win::CORE_MENU).unwrap();
    let items = menu.submenu.as_ref().unwrap();
    assert_eq!(items[0].name, main_win::CORE_LOCAL_ITEM);
    assert_eq!(items.iter().filter(|i| i.name == main_win::CORE_LOCAL_ITEM).count(), 1);
    // lost: said so, and the state told before counts no longer when it is back
    link.connected = false;
    *r.core.link.lock().unwrap() = Some(link.clone());
    r.event(main, AppEvent::Wake);
    assert_eq!(head(&mut r)[1], "nicht verbunden");
    link.connected = true;
    *r.core.link.lock().unwrap() = Some(link);
    r.event(main, AppEvent::Wake);
    assert_eq!(head(&mut r).len(), 1);
    // Ctrl with the key left of 1 opens the list
    assert_eq!(r.h.menus_open(main), 0);
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::LeftOfOne, ctrl)), Flow::UsedUp);
    assert_eq!(r.h.menus_open(main), 1);
}

/// Manage: renamed, moved and removed in the dialog, written with OK only.
#[test]
fn the_favorites_are_managed() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut f = Favorites::default();
    for (label, address) in [("A", "a:1"), ("B", "b:1"), ("C", "c:1")] {
        let c = CoreChoice { remote: true, address: address.into(), ..CoreChoice::default() };
        f.put(crate::link::Favorite::of(&c, label));
    }
    f.save(&settings).unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    let labels = |s: &std::path::Path| -> Vec<String> {
        Favorites::load(s).cores.into_iter().map(|f| f.label).collect()
    };
    r.menu(main_win::CORE_FAVORITES_ITEM);
    let d = r.form(favs::FORM);
    assert_eq!(ui::text(r.root(d), favs::NAME), "A");
    assert!(!ui::enabled(r.root(d), favs::UP) && ui::enabled(r.root(d), favs::DOWN));
    r.click(d, favs::DOWN);
    ui::set_text(r.root(d), favs::NAME, "Alpha");
    r.event(d, AppEvent::Control(Event::Change(favs::NAME.into())));
    r.click(d, favs::DOWN);
    assert!(!ui::enabled(r.root(d), favs::DOWN));
    r.close(d, DialogResult::Cancel);
    assert_eq!(labels(&settings), ["A", "B", "C"], "nothing without OK");

    r.menu(main_win::CORE_FAVORITES_ITEM);
    let d = r.form(favs::FORM);
    r.click(d, favs::DOWN);
    ui::set_text(r.root(d), favs::NAME, "Alpha");
    r.event(d, AppEvent::Control(Event::Change(favs::NAME.into())));
    r.click(d, favs::REMOVE);
    assert_eq!(ui::text(r.root(d), favs::NAME), "C");
    ui::set_text(r.root(d), favs::NAME, "");
    r.event(d, AppEvent::Control(Event::Change(favs::NAME.into())));
    assert!(!ui::enabled(r.root(d), favs::OK), "a name is needed");
    ui::set_text(r.root(d), favs::NAME, "Charlie");
    r.event(d, AppEvent::Control(Event::Change(favs::NAME.into())));
    r.press(d, favs::OK);
    assert_eq!(labels(&settings), ["B", "Charlie"]);
    let main = r.main;
    let item = r.root(main).find_item(&format!("{}1", main_win::FAVORITE_ITEM)).unwrap();
    assert_eq!(item.caption, "Charlie");
}

/// A core that is not reached: the window stays with the core it has and says why; what was
/// typed for the other computer is kept.
#[test]
fn a_core_not_reached_leaves_the_window_with_its_core() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    let local = r.core.clone();
    local.take_sent();
    choose_remote(&mut r, "pi:7040");
    switched(&mut r);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("pi:7040: refused"), "{text}");
    assert!(!local.take_sent().contains(&Command::Shutdown { keep_links: false }));
    let c = CoreChoice::load(&settings);
    assert!(!c.remote);
    assert_eq!(c.address, "pi:7040");
}

/// The access line fills in the fields and is taken out; one that does not read says why and
/// holds OK back; OK keeps the relay and the core ID next to the settings.
#[test]
fn an_access_line_fills_in_the_core_elsewhere() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    ui::set_text(r.root(d), conn::ACCESS, "paxon://connect?name=laptop");
    r.event(d, AppEvent::Control(Event::Change(conn::ACCESS.into())));
    let note = r.root(d).find(conn::NOTE).unwrap().caption().to_string();
    assert!(note.contains("no valid key"), "{note}");
    assert!(!ui::enabled(r.root(d), conn::OK));

    let line = format!(
        "paxon://connect?name=laptop&key={}&relay=wss%3A%2F%2Frelay.example.org&core={CORE}",
        "ab".repeat(32)
    );
    ui::set_text(r.root(d), conn::ACCESS, &format!(" {line} "));
    r.event(d, AppEvent::Control(Event::Change(conn::ACCESS.into())));
    assert_eq!(ui::text(r.root(d), conn::ACCESS), "");
    assert_eq!(ui::text(r.root(d), conn::NAME), "laptop");
    assert_eq!(ui::text(r.root(d), conn::RELAY), "wss://relay.example.org");
    assert_eq!(ui::text(r.root(d), conn::CORE), CORE);
    assert_eq!(ui::text(r.root(d), conn::ADDRESS), "");
    // a short name until the user gives one
    assert_eq!(ui::text(r.root(d), conn::SHORT_NAME), &CORE[..8]);
    assert!(ui::enabled(r.root(d), conn::OK));
    r.calls.borrow_mut().next_core = Some(fake_core(false, "relay relay.example.org"));
    r.press(d, conn::OK);
    tried(&mut r);
    switched(&mut r);
    let c = CoreChoice::load(&settings);
    assert!(c.remote);
    assert_eq!((c.relay.as_str(), c.core.as_str()), ("wss://relay.example.org", CORE));
    assert_eq!(c.key().map(|k| *k.as_bytes()), Some([0xab; 32]));
    assert_eq!(Favorites::load(&settings).position(&c), Some(0));
}

/// QR picture: the access line read from a picture of its code fills in the fields; a picture
/// without one says so.
#[test]
fn the_access_line_is_read_from_a_qr_picture() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.path().join("paxon.toml")));
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    assert!(ui::enabled(r.root(d), conn::QR_PICTURE));

    // the code as a 24-bit BMP, 4 pixels a module with a quiet zone of 4
    let line = format!("paxon://connect?name=laptop&key={}&address=pi%3A9453", "cd".repeat(32));
    let qr = paxon_link::access::Qr::of(&line).unwrap();
    let (scale, quiet) = (4, 4);
    let size = (qr.width + 2 * quiet) * scale;
    let row = (size * 3).div_ceil(4) * 4;
    let mut bmp = Vec::new();
    let file = 54 + row * size;
    for v in [0x4d42u16.to_le_bytes().to_vec(), (file as u32).to_le_bytes().to_vec()] {
        bmp.extend(v);
    }
    bmp.extend([0; 4]);
    bmp.extend(54u32.to_le_bytes());
    bmp.extend(40u32.to_le_bytes());
    bmp.extend((size as i32).to_le_bytes());
    bmp.extend((size as i32).to_le_bytes());
    bmp.extend(1u16.to_le_bytes());
    bmp.extend(24u16.to_le_bytes());
    bmp.extend([0; 24]);
    for y in (0..size).rev() {
        let start = bmp.len();
        for x in 0..size {
            let (mx, my) = (x / scale, y / scale);
            let dark = mx >= quiet
                && my >= quiet
                && mx - quiet < qr.width
                && my - quiet < qr.width
                && qr.is_dark(mx - quiet, my - quiet);
            bmp.extend(if dark { [0; 3] } else { [255; 3] });
        }
        bmp.resize(start + row, 0);
    }
    let picture = dir.path().join("qr.bmp");
    portable::fs::write(&picture, &bmp).unwrap();
    r.calls.borrow_mut().file = Some(picture);
    r.click(d, conn::QR_PICTURE);
    assert_eq!(
        r.calls.borrow().dialogs.last().unwrap().2,
        i18n::form::core_connection::QR_FILTER.text()
    );
    assert_eq!(ui::text(r.root(d), conn::ACCESS), "");
    assert_eq!(ui::text(r.root(d), conn::NAME), "laptop");
    assert_eq!(ui::text(r.root(d), conn::ADDRESS), "pi:9453");
    assert!(ui::enabled(r.root(d), conn::OK));

    let blank = dir.path().join("blank.bmp");
    let mut white = bmp.clone();
    white[54..].fill(255);
    portable::fs::write(&blank, &white).unwrap();
    r.calls.borrow_mut().file = Some(blank);
    r.click(d, conn::QR_PICTURE);
    let note = r.root(d).find(conn::NOTE).unwrap().caption().to_string();
    assert_eq!(note, i18n::form::core_connection::NO_QR.text());
}

/// The connection to the core on another computer lost: after a moment the band over the
/// consoles says since when (at once with a line not sent), Try now asks the link to try
/// again; a key refused offers a new access; back, the band says what was not sent until it
/// is closed.
#[test]
fn a_lost_connection_is_told_in_a_band_over_the_consoles() {
    use crate::app::link_band::SHOWN_AFTER;
    use i18n::main as t;
    use std::sync::atomic::Ordering;
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings));
    let main = r.main;
    let state = |connected, refused| {
        Some(paxcore::LinkState {
            address: "pi:7040".into(),
            local: false,
            connected,
            generation: 0,
            program: String::new(),
            refused,
        })
    };
    let set = |r: &mut Rig, s| {
        *r.core.link.lock().unwrap() = s;
        r.event(main, AppEvent::Wake);
    };
    let shown = |r: &mut Rig, name: &str| r.root(main).find(name).unwrap().visible;
    let text = |r: &mut Rig| {
        crate::controls::caption(r.root(main), main_win::LINK_BAND_TEXT).unwrap_or_default()
    };
    set(&mut r, state(true, false));
    assert!(!shown(&mut r, main_win::LINK_BAND));
    set(&mut r, state(false, false));
    assert!(!shown(&mut r, main_win::LINK_BAND), "not for a short break");
    r.app.ui.link_band.lost = Some(portable::time::Instant::now() - SHOWN_AFTER);
    r.event(main, AppEvent::Wake);
    assert!(shown(&mut r, main_win::LINK_BAND));
    assert!(text(&mut r).contains("(seit 0:03)"), "{}", text(&mut r));
    assert!(shown(&mut r, main_win::LINK_BAND_HERE));
    r.click(main, main_win::LINK_BAND_RETRY);
    assert_eq!(r.core.tried.load(Ordering::SeqCst), 1);
    // a line typed meanwhile does not go, and the band says so
    r.core.refuse.store(true, Ordering::SeqCst);
    let input = input_name(1);
    r.root(main).find_mut(&input).unwrap().input_line_mut().unwrap().restore("Hallo", &[]);
    r.event(main, AppEvent::Control(Event::SendText(input.as_str().into(), "Hallo".into())));
    assert!(text(&mut r).ends_with(t::LINK_BAND_UNSENT_ONE.text()), "{}", text(&mut r));
    // it stays in the input line, as new text
    let il = r.root(main).find(&input).unwrap().input_line().unwrap();
    assert!(il.sent().iter().all(|s| !s), "{:?}", il.sent());
    r.event(main, AppEvent::Control(Event::SendText(input.as_str().into(), "Hallo".into())));
    assert!(text(&mut r).contains("2 Zeilen"), "{}", text(&mut r));
    // the key refused: a new access instead
    set(&mut r, state(false, true));
    let caption = crate::controls::caption(r.root(main), main_win::LINK_BAND_RETRY);
    assert_eq!(caption.as_deref(), Some(t::LINK_BAND_NEW_ACCESS.text()));
    r.click(main, main_win::LINK_BAND_RETRY);
    let d = r.form(conn::FORM);
    r.press(d, conn::CANCEL);
    // back: what was not sent, until closed
    r.core.refuse.store(false, Ordering::SeqCst);
    set(&mut r, state(true, false));
    assert!(shown(&mut r, main_win::LINK_BAND));
    assert!(!shown(&mut r, main_win::LINK_BAND_HERE));
    assert!(text(&mut r).contains("2 Zeilen"), "{}", text(&mut r));
    r.click(main, main_win::LINK_BAND_RETRY);
    assert!(!shown(&mut r, main_win::LINK_BAND));
    // or until the next line goes
    set(&mut r, state(false, false));
    r.core.refuse.store(true, Ordering::SeqCst);
    r.event(main, AppEvent::Control(Event::SendText(input.as_str().into(), "Hallo".into())));
    r.core.refuse.store(false, Ordering::SeqCst);
    set(&mut r, state(true, false));
    assert!(shown(&mut r, main_win::LINK_BAND));
    r.event(main, AppEvent::Control(Event::SendText(input.as_str().into(), "Hallo".into())));
    assert!(!shown(&mut r, main_win::LINK_BAND));
    // lost and back again without a line lost: nothing to close
    set(&mut r, state(false, false));
    set(&mut r, state(true, false));
    assert!(!shown(&mut r, main_win::LINK_BAND));
}

/// An access line on the clipboard is taken in when Add another computer opens, and the line
/// below it says what it holds; By hand shows the fields and makes the dialog higher. OK tries
/// the core first: not reached, the dialog says why and offers to add it all the same, which
/// puts it into the list without going over to it; a key it does not know cannot be added.
#[test]
fn a_computer_is_tried_before_it_is_added() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    let line = format!("paxon://connect?name=laptop&key={}&address=pi%3A9453", "cd".repeat(32));
    r.calls.borrow_mut().clipboard = Some(format!("{line}\n"));
    r.calls.borrow_mut().try_fails =
        Some(crate::link::ConnectError::Other("pi:9453: refused".into()));
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    assert_eq!(ui::text(r.root(d), conn::ADDRESS), "pi:9453");
    assert_eq!(ui::text(r.root(d), conn::SHORT_NAME), "pi");
    assert_eq!(note(&mut r, d), i18n::form::core_connection::FROM_CLIPBOARD.text());
    let holds = r.root(d).find(conn::HOLDS).unwrap().caption().to_string();
    assert_eq!(holds, "Enthält: Adresse pi:9453 · Schlüssel „laptop“");
    // By hand
    let h = r.root(d).rect.h;
    assert!(!shown_in(&mut r, d, conn::KEY));
    r.click(d, conn::BY_HAND);
    assert!(shown_in(&mut r, d, conn::KEY));
    let higher = r.root(d).rect.h;
    assert_eq!(higher - h, crate::forms::core_connection::HAND_HEIGHT);
    r.click(d, conn::BY_HAND);
    assert!(!shown_in(&mut r, d, conn::KEY));

    // not reached: why, and Add anyway in place of OK
    r.press(d, conn::OK);
    tried(&mut r);
    let why = note(&mut r, d);
    assert!(why.contains("(pi:9453: refused)") && why.contains("Trotzdem"), "{why}");
    assert!(!shown_in(&mut r, d, conn::OK) && shown_in(&mut r, d, conn::ANYWAY));
    assert_eq!(r.calls.borrow().tried.len(), 1);
    // a field changed: tried anew
    r.event(d, AppEvent::Control(Event::Change(conn::NAME.into())));
    assert!(shown_in(&mut r, d, conn::OK) && ui::enabled(r.root(d), conn::OK));
    r.press(d, conn::OK);
    tried(&mut r);
    assert_eq!(r.calls.borrow().tried.len(), 2);
    r.click(d, conn::ANYWAY);
    assert!(r.h.find(conn::FORM).is_none(), "closed");
    let f = Favorites::load(&settings);
    assert_eq!(f.cores[0].label, "pi");
    assert_eq!(f.cores[0].address, "pi:9453");
    assert!(r.app.switching.is_none(), "not gone over to it");
    assert!(!CoreChoice::load(&settings).remote);

    // a key it does not know: no Add anyway
    r.calls.borrow_mut().clipboard = None;
    r.calls.borrow_mut().try_fails =
        Some(crate::link::ConnectError::UnknownKey { at: "pi:9453".into() });
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    assert_eq!(ui::text(r.root(d), conn::ADDRESS), "", "nothing on the clipboard");
    assert_eq!(note(&mut r, d), i18n::form::core_connection::NOTE.text());
    type_core(&mut r, d, "pi:9453", &"ef".repeat(32));
    r.press(d, conn::OK);
    tried(&mut r);
    assert_eq!(note(&mut r, d), i18n::form::core_connection::UNKNOWN_KEY.text());
    assert!(shown_in(&mut r, d, conn::OK) && !ui::enabled(r.root(d), conn::OK));
    assert!(!shown_in(&mut r, d, conn::ANYWAY));
    r.press(d, conn::CANCEL);
    assert_eq!(Favorites::load(&settings).cores.len(), 1);
}

/// Reached, the core goes into the list under the name of its computer, in place of the short
/// name the dialog put in, but not of one typed.
#[test]
fn a_computer_reached_is_named_as_it_tells() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    r.calls.borrow_mut().tried_computer = "shack".into();
    r.calls.borrow_mut().next_core = Some(fake_core(false, "pi:9453"));
    let line = format!("paxon://connect?name=laptop&key={}&address=pi%3A9453", "cd".repeat(32));
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    ui::set_text(r.root(d), conn::ACCESS, &line);
    r.event(d, AppEvent::Control(Event::Change(conn::ACCESS.into())));
    assert_eq!(ui::text(r.root(d), conn::SHORT_NAME), "pi");
    r.press(d, conn::OK);
    assert_eq!(note(&mut r, d), i18n::form::core_connection::TRYING.text());
    assert!(!ui::enabled(r.root(d), conn::OK));
    tried(&mut r);
    switched(&mut r);
    assert_eq!(Favorites::load(&settings).cores[0].label, "shack");
    assert!(CoreChoice::load(&settings).remote);
    assert_eq!(core_label(&mut r), "shack");

    // typed: kept
    choose_remote(&mut r, "laptop:7040");
    assert_eq!(Favorites::load(&settings).cores[1].label, "Pi");
}

/// Manage, Change access: the favourite's new access, tried, in Manage's copy, written with its
/// OK; the core the window works with takes it from its next start on.
#[test]
fn a_favorite_gets_a_new_access() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let old = CoreChoice {
        remote: true,
        address: "pi:7040".into(),
        name: "laptop".into(),
        key: "ab".repeat(32),
        ..CoreChoice::default()
    };
    let mut f = Favorites::default();
    f.put(crate::link::Favorite::of(&old, "Pi"));
    f.save(&settings).unwrap();
    old.save(&settings).unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    r.menu(main_win::CORE_FAVORITES_ITEM);
    let m = r.form(favs::FORM);
    assert!(ui::enabled(r.root(m), favs::CHANGE_ACCESS));
    r.click(m, favs::CHANGE_ACCESS);
    let d = r.form(conn::FORM);
    let title = i18n::form::core_connection::TITLE_CHANGE.text();
    assert_eq!(r.root(d).window().unwrap().caption, title);
    assert_eq!(ui::text(r.root(d), conn::SHORT_NAME), "Pi");
    assert_eq!(ui::text(r.root(d), conn::KEY), "ab".repeat(32));
    assert_eq!(note(&mut r, d), i18n::form::core_connection::NOTE_CHANGE.text());
    type_core(&mut r, d, "pi:7040", &"cd".repeat(32));
    r.press(d, conn::OK);
    tried(&mut r);
    assert!(r.h.find(conn::FORM).is_none(), "closed");
    assert!(r.app.switching.is_none(), "the window stays with its core");
    assert_eq!(Favorites::load(&settings).cores[0].key, "ab".repeat(32), "not before OK");
    r.press(m, favs::OK);
    let f = Favorites::load(&settings);
    assert_eq!((f.cores[0].label.as_str(), f.cores[0].key.clone()), ("Pi", "cd".repeat(32)));
    assert_eq!(CoreChoice::load(&settings).key, "cd".repeat(32));
}

/// What is typed for a station when the window goes over to another core belongs to the old one.
#[test]
fn an_open_station_is_kept_by_the_core_it_belongs_to() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings));
    let local = r.core.clone();
    r.core(CoreEvent::Stations { stations: vec![paxcore::Station::new("DB0ABC")] });
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    ui::set_text(r.root(s), stations_win::NAME, "Testdigi");
    local.take_sent();
    let remote = fake_core(false, "pi:7040");
    r.calls.borrow_mut().next_core = Some(remote.clone());
    choose_remote(&mut r, "pi:7040");
    switched(&mut r);
    assert!(r.h.find(stations_win::FORM).is_none());
    let changed = |c: &Command| matches!(c, Command::ChangeStation { station: Some(e), .. } if e.name == "Testdigi");
    let sent = local.take_sent();
    let at = |f: &dyn Fn(&Command) -> bool| sent.iter().position(f);
    let left = at(&|c| matches!(c, Command::Shutdown { .. })).expect("left");
    assert!(at(&changed).is_some_and(|i| i < left), "{sent:?}");
    let sent = remote.take_sent();
    assert!(!sent.iter().any(|c| matches!(c, Command::ChangeStation { .. })), "{sent:?}");
}

/// A core that is not reached changes nothing of the one the window has: the switcher shows it
/// again, with how it runs.
#[test]
fn a_failed_change_of_core_keeps_what_is_known_of_the_core() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings));
    let main = r.main;
    r.event(main, AppEvent::Wake);
    r.core(CoreEvent::CoreState {
        run: paxcore::CoreRun::Background,
        up: 7200,
        clients: 2,
        reach: None,
        relay: None,
    });
    let shown = |r: &mut Rig| {
        let menu = r.root(main).find_item(main_win::CORE_MENU).unwrap();
        (menu.hint.clone(), menu.mark.unwrap().tone)
    };
    let before = shown(&mut r);
    assert!(before.0.contains("2 Fenster"), "{before:?}");
    choose_remote(&mut r, "pi:7040");
    assert_ne!(shown(&mut r), before);
    switched(&mut r);
    r.event(main, AppEvent::Wake);
    assert_eq!(shown(&mut r), before);
}
