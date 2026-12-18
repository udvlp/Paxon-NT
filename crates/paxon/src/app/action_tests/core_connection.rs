//! File › Core connection: the core on another computer, from an access line pasted in.

use super::*;
use paxon::forms::core_connection::id as conn;
use paxon::link::CoreChoice;

const CORE: &str = "6m3jrlmhm7cphmsmkvyib7j4se";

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
    r.press(d, conn::OK);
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
