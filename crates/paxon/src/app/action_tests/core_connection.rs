//! File › Core connection: the core on another computer, from an access line pasted in.

use super::*;
use crate::app::fake_core::FakeCore;
use crate::forms::core_connection::id as conn;
use crate::link::CoreChoice;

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

/// File › Core connection with the core on another computer at `address`, OK.
fn choose_remote(r: &mut Rig, address: &str) {
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    ui::set_checked(r.root(d), conn::REMOTE, true);
    r.click(d, conn::REMOTE);
    ui::set_text(r.root(d), conn::ADDRESS, address);
    ui::set_text(r.root(d), conn::NAME, "laptop");
    ui::set_text(r.root(d), conn::KEY, &"ab".repeat(32));
    r.event(d, AppEvent::Control(Event::Change(conn::KEY.into())));
    assert!(ui::enabled(r.root(d), conn::OK));
    r.press(d, conn::OK);
}

/// File › Core connection with the core of this computer, OK.
fn choose_local(r: &mut Rig) {
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    ui::set_checked(r.root(d), conn::REMOTE, false);
    ui::set_checked(r.root(d), conn::LOCAL, true);
    r.click(d, conn::LOCAL);
    r.press(d, conn::OK);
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

/// OK in File › Core connection takes the window to the other core at once and back, without
/// a new start: it leaves the old core, asks the new one for its state, and the input lines
/// show what was written ahead for each core.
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
    assert!(local.take_sent().contains(&Command::Shutdown { keep_links: false }), "left");
    let sent = remote.take_sent();
    assert!(sent.iter().any(|c| matches!(c, Command::Snapshot { .. })), "{sent:?}");
    assert!(sent.iter().any(|c| matches!(c, Command::CoreSettings { .. })), "{sent:?}");
    assert!(sent.iter().any(|c| matches!(c, Command::JournalPage { .. })), "{sent:?}");
    assert_eq!(input_text(&mut r, 1), "", "the local core's text stays with it");
    write_ahead(&mut r, 1, "fern");
    let buffers = dir.path().join("Text Buffers");
    let kept = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default();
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
    // the core it runs on already: nothing to change
    choose_local(&mut r);
    assert!(r.app.switching.is_none());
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
    ui::set_checked(r.root(d), conn::REMOTE, true);
    r.click(d, conn::REMOTE);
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
    assert!(ui::enabled(r.root(d), conn::OK));
    r.calls.borrow_mut().next_core = Some(fake_core(false, "relay relay.example.org"));
    r.press(d, conn::OK);
    switched(&mut r);
    let c = CoreChoice::load(&settings);
    assert!(c.remote);
    assert_eq!((c.relay.as_str(), c.core.as_str()), ("wss://relay.example.org", CORE));
    assert_eq!(c.key().map(|k| *k.as_bytes()), Some([0xab; 32]));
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
    assert!(!ui::enabled(r.root(d), conn::QR_PICTURE));
    ui::set_checked(r.root(d), conn::REMOTE, true);
    r.click(d, conn::REMOTE);
    assert!(ui::enabled(r.root(d), conn::QR_PICTURE));

    // the code as a 24-bit BMP, 4 pixels a module with a quiet zone of 4
    let line = format!("paxon://connect?name=laptop&key={}&address=pi%3A9453", "cd".repeat(32));
    let qr = paxon_core::access::Qr::of(&line).unwrap();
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
    std::fs::write(&picture, &bmp).unwrap();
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
    std::fs::write(&blank, &white).unwrap();
    r.calls.borrow_mut().file = Some(blank);
    r.click(d, conn::QR_PICTURE);
    let note = r.root(d).find(conn::NOTE).unwrap().caption().to_string();
    assert_eq!(note, i18n::form::core_connection::NO_QR.text());
}
