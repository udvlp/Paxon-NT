//! Files over the computer boundary: a file to send goes to the core's computer first, File ›
//! Files on the core fetches a received file, a folder of the settings is chosen there.

use super::*;
use crate::forms::core_files::id as files;
use paxcore::{FolderEntry, SendSource};

/// The window on a core on another computer.
fn remote(r: &mut Rig) {
    *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: "pi:9453".into(),
        local: false,
        connected: true,
        generation: 0,
        program: String::new(),
        refused: false,
    });
    r.core(CoreEvent::Message { text: String::new() });
}

/// Running without a window: the two services only for the core of this computer (K-8, V9),
/// the way it runs now checked, what it means below; with a core on another computer the two
/// other ways, and nothing while that runs as a service. Stop core only with a core.
#[test]
fn only_the_local_core_becomes_a_service() {
    use crate::forms::remote_access::id as remote;
    use i18n::form::remote_access as t;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    // which ways can be chosen, the one checked, Stop, the note
    let page = |r: &mut Rig| {
        r.menu(main_win::REMOTE_ACCESS_ITEM);
        let d = r.form(remote::FORM);
        let root = r.root(d);
        let ways =
            [remote::RUN_WINDOW, remote::RUN_BACKGROUND, remote::RUN_USER, remote::RUN_SYSTEM];
        let on = ways.map(|w| ui::enabled(root, w));
        let checked = ways.iter().position(|w| ui::checked(root, w));
        let stop = ui::enabled(root, remote::STOP);
        let note = crate::controls::caption(root, remote::RUN_NOTE).unwrap_or_default();
        r.close(d, DialogResult::Cancel);
        (on, checked, stop, note)
    };
    let (on, checked, stop, note) = page(&mut r);
    // (the computer's service takes the default settings only, which a test has not)
    assert_eq!((on, checked, stop), ([true, true, true, false], Some(0), true));
    assert_eq!(note, t::RUN_WINDOW_NOTE.text());
    let link = |r: &mut Rig, local: bool| {
        *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
            address: "127.0.0.1:9453".into(),
            local,
            connected: true,
            generation: 0,
            program: String::new(),
            refused: false,
        });
        r.core(CoreEvent::Message { text: String::new() });
    };
    link(&mut r, true);
    assert!(page(&mut r).2);
    // on after the window: chosen and applied, it is the setting
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    // (as a click on it does)
    ui::set_checked(r.root(d), remote::RUN_WINDOW, false);
    ui::set_checked(r.root(d), remote::RUN_BACKGROUND, true);
    r.click(d, remote::RUN_BACKGROUND);
    let note = crate::controls::caption(r.root(d), remote::RUN_NOTE).unwrap_or_default();
    assert_eq!(note, t::RUN_BACKGROUND_NOTE.text());
    r.press(d, remote::OK);
    assert!(r.app.config.general.core_keep_running);
    assert_eq!(page(&mut r).1, Some(1));
    // another computer: no services there, and where they are set up
    link(&mut r, false);
    let (on, checked, stop, note) = page(&mut r);
    assert_eq!((on, checked, stop), ([true, true, false, false], Some(1), true));
    assert!(note.starts_with(t::RUN_BACKGROUND_NOTE.text()), "{note}");
    // that core runs as a service: nothing to choose
    r.core(CoreEvent::CoreState {
        run: paxcore::CoreRun::Service,
        up: 60,
        clients: 1,
        reach: None,
        relay: None,
    });
    let (on, checked, _, note) = page(&mut r);
    assert_eq!((on, checked), ([false; 4], None));
    assert!(!note.is_empty() && !note.contains(t::RUN_BACKGROUND_NOTE.text()), "{note}");
}

fn entry(name: &str, folder: bool, size: u64) -> FolderEntry {
    FolderEntry { name: name.into(), folder, size, modified: "2026-12-19 10:04".into() }
}

/// A file of this computer is uploaded piece by piece (each after the answer to the last),
/// then sent from where the core put it.
#[test]
fn a_file_to_send_is_uploaded_first() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    remote(&mut r);
    let dir = temp_dir("upload");
    let a = dir.join("bild.jpg");
    portable::fs::write(&a, vec![7u8; 300 * 1024]).unwrap();
    r.calls.borrow_mut().files = vec![a.clone()];
    r.connect(1, "DB0XYZ");
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    r.core.take_sent();
    r.click(w, send::DONE);
    let mut pieces = Vec::new();
    loop {
        let sent = r.core.take_sent();
        let Some((request, offset, len, last)) = sent.iter().find_map(|c| match c {
            Command::Upload { request, offset, data, last, name, .. } => {
                assert_eq!(name, "bild.jpg");
                Some((*request, *offset, data.len(), *last))
            }
            _ => None,
        }) else {
            panic!("no piece: {sent:?}")
        };
        assert!(!sent.iter().any(|c| matches!(c, Command::SendFile { .. })));
        pieces.push((offset, len, last));
        let path = if last { "/home/pi/.paxon/paxon-uploads/1/bild.jpg" } else { "" };
        r.core(CoreEvent::Uploaded { request, path: path.into(), error: String::new() });
        if last {
            break;
        }
    }
    assert_eq!(pieces, [(0, 256 * 1024, false), (256 * 1024, 44 * 1024, true)]);
    let sent = r.core.take_sent();
    let file = sent
        .iter()
        .find_map(|c| match c {
            Command::SendFile { channel: CH1, file } => Some(file.clone()),
            _ => None,
        })
        .expect("sent from the core's computer");
    assert!(
        matches!(&file.source, SendSource::File { path, .. } if path.to_string_lossy() == "/home/pi/.paxon/paxon-uploads/1/bild.jpg")
    );
    let _ = portable::fs::remove_dir_all(dir);
}

/// File › Files on …: the places, a folder opened, a file fetched in pieces.
#[test]
fn a_received_file_is_fetched_from_the_core() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.config.files.receive = "/home/pi/Empfang/".into();
    // only with a core on another computer
    assert_eq!(r.action(main_win::CORE_FILES, "Enabled"), Some(false));
    remote(&mut r);
    assert_eq!(r.action(main_win::CORE_FILES, "Enabled"), Some(true));
    r.core.take_sent();
    r.menu(main_win::CORE_FILES_ITEM);
    let d = r.form(files::FORM);
    let asked = |r: &mut Rig| {
        r.core.take_sent().iter().find_map(|c| match c {
            Command::ListFolder { request, path } => Some((*request, path.clone())),
            _ => None,
        })
    };
    let (request, path) = asked(&mut r).unwrap();
    assert_eq!(path, "");
    r.core(CoreEvent::Folder {
        request,
        path: String::new(),
        entries: vec![
            entry("/home/pi/Empfang", true, 0),
            entry("/home/pi", true, 0),
            entry("/", true, 0),
        ],
        error: String::new(),
    });
    // the places say what they are
    let rows = r.root(d).find_list(files::LIST).unwrap().rows.clone();
    let names: Vec<_> = rows.iter().map(|r| r.cells[0].as_str()).collect();
    assert_eq!(
        names,
        ["/home/pi/Empfang (empfangene Dateien)", "/home/pi (persönlicher Ordner)", "/"]
    );
    assert!(!ui::enabled(r.root(d), files::UP));
    assert!(!r.root(d).find(files::DEFAULT).unwrap().visible, "only to choose a folder");
    widgets::lists::select_row(r.root(d).find_list_mut(files::LIST).unwrap(), Some(0));
    r.event(d, AppEvent::Control(Event::DoubleClick(files::LIST.into())));
    let (request, path) = asked(&mut r).unwrap();
    assert_eq!(path, "/home/pi/Empfang");
    r.core(CoreEvent::Folder {
        request,
        path: path.clone(),
        entries: vec![entry("alt", true, 0), entry("bild.jpg", false, 300_000)],
        error: String::new(),
    });
    assert_eq!(r.root(d).find(files::PATH).unwrap().caption(), "/home/pi/Empfang");
    let rows = r.root(d).find_list(files::LIST).unwrap().rows.clone();
    assert_eq!(rows[1].cells, vec!["bild.jpg", "293 KB", "2026-12-19 10:04"]);

    let dir = temp_dir("download");
    let target = dir.join("bild.jpg");
    r.calls.borrow_mut().save = Some(target.clone());
    widgets::lists::select_row(r.root(d).find_list_mut(files::LIST).unwrap(), Some(1));
    r.click(d, files::TAKE);
    assert_eq!(r.calls.borrow().save_names, ["bild.jpg"]);
    let mut offset = 0u64;
    loop {
        let (request, at) = r
            .core
            .take_sent()
            .iter()
            .find_map(|c| match c {
                Command::Download { request, path, offset } => {
                    assert_eq!(path, "/home/pi/Empfang/bild.jpg");
                    Some((*request, *offset))
                }
                _ => None,
            })
            .expect("a piece asked for");
        assert_eq!(at, offset);
        let n = (300_000 - offset).min(200_000) as usize;
        r.core(CoreEvent::Downloaded {
            request,
            path: "/home/pi/Empfang/bild.jpg".into(),
            offset,
            size: 300_000,
            data: vec![5; n],
            error: String::new(),
        });
        offset += n as u64;
        if offset >= 300_000 {
            break;
        }
    }
    assert_eq!(portable::fs::read(&target).unwrap().len(), 300_000);
    let note = r.root(d).find(files::NOTE).unwrap().caption().to_string();
    assert!(note.contains("bild.jpg"), "{note}");
    // up again, from the root to the places
    for (path, above) in [("", "/home/pi"), ("/", "")] {
        if !path.is_empty() {
            r.click(d, files::UP);
            let (request, _) = asked(&mut r).unwrap();
            r.core(CoreEvent::Folder {
                request,
                path: path.into(),
                entries: vec![entry("home", true, 0)],
                error: String::new(),
            });
        }
        r.click(d, files::UP);
        assert_eq!(asked(&mut r).unwrap().1, above);
    }
    let _ = portable::fs::remove_dir_all(dir);
}

/// The connection to the core made anew without what came meanwhile: a download under way
/// gets no more pieces; it ends with a message and leaves no half file (CC-17).
#[test]
fn a_download_ends_when_the_core_is_connected_anew() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    remote(&mut r);
    r.core.take_sent();
    r.menu(main_win::CORE_FILES_ITEM);
    let d = r.form(files::FORM);
    let request = r
        .core
        .take_sent()
        .iter()
        .find_map(|c| match c {
            Command::ListFolder { request, .. } => Some(*request),
            _ => None,
        })
        .unwrap();
    r.core(CoreEvent::Folder {
        request,
        path: "/home/pi".into(),
        entries: vec![entry("bild.jpg", false, 300_000)],
        error: String::new(),
    });
    let dir = temp_dir("download-lost");
    let target = dir.join("bild.jpg");
    r.calls.borrow_mut().save = Some(target.clone());
    widgets::lists::select_row(r.root(d).find_list_mut(files::LIST).unwrap(), Some(0));
    r.click(d, files::TAKE);
    assert!(target.exists());
    // (the message of `remote`)
    while let Some(m) = r.h.find(msg_box::FORM) {
        r.close(m, DialogResult::Ok);
    }
    // the link asks for the state anew
    r.core.link.lock().unwrap().as_mut().unwrap().generation = 1;
    let main = r.main;
    r.event(main, AppEvent::Wake);
    r.event(main, AppEvent::Wake);
    assert!(!target.exists(), "no half file");
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("bild.jpg") && text.contains("verloren"), "{text}");
    let _ = portable::fs::remove_dir_all(dir);
}

/// A folder of the settings is chosen on the core's computer: the dialog starts at the
/// folder in the edit and puts the one chosen there.
#[test]
fn a_folder_of_the_settings_is_chosen_on_the_core() {
    use crate::forms::files::id as page;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    remote(&mut r);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    ui::set_text(r.root(s), page::RECEIVE_FOLDER, "/home/pi/Empfang");
    r.core.take_sent();
    r.click(s, page::RECEIVE_BROWSE);
    // not this computer's folder dialog
    assert!(r.calls.borrow().dialogs.is_empty());
    let d = r.form(files::FORM);
    let shown = |r: &mut Rig, name: &str| r.root(d).find(name).unwrap().visible;
    assert!(shown(&mut r, files::CHOOSE) && shown(&mut r, files::DEFAULT));
    assert!(!shown(&mut r, files::TAKE));
    let (request, path) = r
        .core
        .take_sent()
        .iter()
        .find_map(|c| match c {
            Command::ListFolder { request, path } => Some((*request, path.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(path, "/home/pi/Empfang");
    r.core(CoreEvent::Folder {
        request,
        path: path.clone(),
        entries: vec![entry("neu", true, 0), entry("bild.jpg", false, 5)],
        error: String::new(),
    });
    // the folder selected is chosen
    widgets::lists::select_row(r.root(d).find_list_mut(files::LIST).unwrap(), Some(0));
    r.click(d, files::CHOOSE);
    assert!(r.h.find(files::FORM).is_none());
    assert_eq!(ui::text(r.root(s), page::RECEIVE_FOLDER), "/home/pi/Empfang/neu");

    // back to the default folder: empty while the core has not told it, then the core's
    r.click(s, page::RECEIVE_BROWSE);
    let d = r.form(files::FORM);
    r.click(d, files::DEFAULT);
    assert!(r.h.find(files::FORM).is_none());
    assert_eq!(ui::text(r.root(s), page::RECEIVE_FOLDER), "");
    r.app.core_folders = Some(paxcore::DefaultFolders {
        receive: "/home/pi/Downloads".into(),
        remote: "/home/pi/Documents/Paxon".into(),
    });
    for (browse, edit, default) in [
        (page::RECEIVE_BROWSE, page::RECEIVE_FOLDER, "/home/pi/Downloads"),
        (page::REMOTE_BROWSE, page::REMOTE_FOLDER, "/home/pi/Documents/Paxon"),
    ] {
        ui::set_text(r.root(s), edit, "/srv/paxon");
        r.click(s, browse);
        let d = r.form(files::FORM);
        r.click(d, files::DEFAULT);
        assert_eq!(ui::text(r.root(s), edit), default);
    }
}

/// The station disconnects while its file is uploaded and another one connects on the channel:
/// the file is not sent to that one, and the window says so.
#[test]
fn a_file_uploaded_is_not_sent_to_another_station() {
    a_file_uploaded_is_not_sent(|r| r.connect(1, "DL1XYZ"));
}

/// Nor to the same station once it has connected anew.
#[test]
fn a_file_uploaded_is_not_sent_over_another_connection() {
    a_file_uploaded_is_not_sent(|r| {
        let channel = paxcore::ChannelNo::new(1).unwrap();
        r.core(CoreEvent::Disconnected { channel, reason: paxcore::DisconnectReason::Normal });
        r.connect(1, "DB0XYZ");
    });
}

fn a_file_uploaded_is_not_sent(meanwhile: impl FnOnce(&mut Rig)) {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    remote(&mut r);
    let dir = temp_dir(&format!("upload-other-{:?}", std::thread::current().id()));
    let a = dir.join("bild.jpg");
    portable::fs::write(&a, b"bild").unwrap();
    r.calls.borrow_mut().files = vec![a];
    r.connect(1, "DB0XYZ");
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    r.core.take_sent();
    r.click(w, send::DONE);
    let request = r.core.take_sent().iter().find_map(|c| match c {
        Command::Upload { request, last: true, .. } => Some(*request),
        _ => None,
    });
    while let Some(m) = r.h.find(msg_box::FORM) {
        r.close(m, DialogResult::Ok);
    }
    meanwhile(&mut r);
    let path = "/home/pi/bild.jpg".into();
    r.core(CoreEvent::Uploaded { request: request.unwrap(), path, error: String::new() });
    let sent = r.core.take_sent();
    assert!(!sent.iter().any(|c| matches!(c, Command::SendFile { .. })), "{sent:?}");
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("bild.jpg") && text.contains("DB0XYZ"), "{text}");
    let _ = portable::fs::remove_dir_all(dir);
}
