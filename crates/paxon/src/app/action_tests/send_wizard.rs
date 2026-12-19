//! The send wizard, its templates and parts, and what is dropped on the main window.

use super::*;

/// Text to send, as the wizard makes it.
fn text_file() -> paxcore::SendFile {
    crate::sendfile::text_to_send(
        "x",
        false,
        &crate::sendfile::Options::new(crate::sendfile::SendProtocol::Text),
    )
    .unwrap()
}

#[test]
fn send_wizard_queues_files() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send");
    let a = dir.join("a.bin");
    std::fs::write(&a, vec![7u8; 40 * 1024]).unwrap();
    r.calls.borrow_mut().files = vec![a.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    assert!(!r.h.is_modal(w));
    assert_eq!(r.root(w).caption(), "Senden - nicht verbunden");
    let stack = &r.root(w).find(send::QUEUE_PAGES).unwrap().kind;
    assert!(matches!(stack, Kind::Stack(s) if s.page_index == 2), "{stack:?}");
    assert!(!ui::enabled(r.root(w), send::DONE));
    assert_eq!(ui::text(r.root(w), send::PROTOCOL_HEADING), "");
    assert_eq!(r.root(w).find(send::PROTOCOL_HEADING).unwrap().caption(), "AutoBin");
    // a second click does not open a second wizard for the channel
    r.menu(main_win::SEND_ITEM);
    assert_eq!(r.h.names().iter().filter(|n| *n == send::FORM).count(), 1);

    r.click(w, send::NEXT);
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::FILES_PAGE);
    r.click(w, send::ADD_FILE);
    assert_eq!(ui::list_items(r.root(w), send::FILES), vec![a.to_string_lossy().to_string()]);
    r.click(w, send::NEXT);
    // the text page is skipped
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::OPTIONS_PAGE);
    ui::set_checked(r.root(w), send::SPLIT, true);
    r.click(w, send::SPLIT);
    // a size out of range is corrected when the field is left
    for (typed, kept, parts) in [("3", "5", "8"), ("", "5", "8"), ("20000", "10240", "1")] {
        ui::set_text(r.root(w), send::PART_SIZE, typed);
        r.event(w, AppEvent::Control(Event::Change(send::PART_SIZE.into())));
        r.event(w, AppEvent::Control(Event::Exit(send::PART_SIZE.into())));
        assert_eq!(ui::text(r.root(w), send::PART_SIZE), kept);
        let rows = r.root(w).find_list(send::PARTS).unwrap().rows.clone();
        assert_eq!(rows[0].cells[2], parts, "{typed}");
    }
    ui::set_text(r.root(w), send::PART_SIZE, "16");
    r.event(w, AppEvent::Control(Event::Change(send::PART_SIZE.into())));
    let rows = r.root(w).find_list(send::PARTS).unwrap().rows.clone();
    assert_eq!(rows[0].cells, vec!["a.bin", "40 kB", "3", ""]);
    r.click(w, send::BACK);
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::FILES_PAGE);

    // connected: Fertigstellen queues the parts and closes the wizard
    r.connect(1, "DB0XYZ");
    assert_eq!(r.root(w).caption(), "Senden - DB0XYZ");
    assert!(ui::enabled(r.root(w), send::DONE));
    r.click(w, send::DONE);
    assert!(r.h.find(send::FORM).is_none());
    // the connection's send queue as the core reports it: the running file and those waiting
    let files = vec!["a.bin.p01".to_string(), "a.bin.p02".to_string(), "a.bin.p03".to_string()];
    r.core(CoreEvent::SendQueue { channel: ch(1), files: files.clone(), waiting: 2 });
    assert_eq!(r.app.queue_names(1), files);
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    let stack = &r.root(w).find(send::QUEUE_PAGES).unwrap().kind;
    assert!(matches!(stack, Kind::Stack(s) if s.page_index == 0), "{stack:?}");
    // "Alle löschen": only while a file waits behind the one being sent
    assert!(ui::enabled(r.root(w), send::QUEUE_DELETE));
    r.click(w, send::QUEUE_DELETE);
    r.core(CoreEvent::SendQueue { channel: ch(1), files: files[..1].to_vec(), waiting: 0 });
    assert_eq!(ui::list_items(r.root(w), send::QUEUE), files[..1]);
    assert!(!ui::enabled(r.root(w), send::QUEUE_DELETE));
    r.core(CoreEvent::SendQueue { channel: ch(1), files: Vec::new(), waiting: 0 });
    let stack = &r.root(w).find(send::QUEUE_PAGES).unwrap().kind;
    assert!(matches!(stack, Kind::Stack(s) if s.page_index == 1), "{stack:?}");
    assert!(!ui::enabled(r.root(w), send::QUEUE_DELETE));
    r.core(CoreEvent::SendQueue { channel: ch(1), files: files.clone(), waiting: 2 });
    assert!(ui::enabled(r.root(w), send::QUEUE_DELETE));
    r.core(CoreEvent::Channel {
        info: ChannelInfo {
            channel: ch(1),
            status: ConnStatus::Disconnected,
            ..ChannelInfo::default()
        },
    });
    assert!(r.app.queue_names(1).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

/// Signing runs on another thread: meanwhile the windows take no input and the wizard cannot
/// be closed; the result is taken when it ends, the wizard closes if all went well.
#[test]
fn send_wizard_waits_for_signing() {
    use crate::app::sendfile_dlg::Made;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.connect(1, "DB0XYZ");
    let main = r.main;
    for ok in [false, true] {
        r.menu(main_win::SEND_ITEM);
        let w = r.form(send::FORM);
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let mut wait = Some(wait);
        let app = &mut r.app;
        r.h.event(w, AppEvent::Wake, &mut |cx, _| {
            let wait = wait.take().unwrap();
            app.start_signing(cx, w, move || {
                let _ = wait.recv();
                Made::Text(if ok {
                    Ok(text_file())
                } else {
                    Err(crate::sendfile::SendError::Prepare(transfer::PrepareError::Io(
                        std::io::Error::other("kaputt"),
                    )))
                })
            });
            Flow::Continue
        });
        assert!(!r.root(main).enabled && !r.root(w).enabled);
        r.close(w, DialogResult::Cancel);
        assert!(r.h.find(send::FORM).is_some());
        assert_eq!(r.event(main, AppEvent::KeyDown(Key::Enter, Mods::default())), Flow::UsedUp);
        r.event(main, AppEvent::Wake);
        assert!(r.app.ui.signing.is_some());
        go.send(()).unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while r.app.ui.signing.is_some() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(5));
            r.event(main, AppEvent::Wake);
        }
        assert!(r.app.ui.signing.is_none());
        assert!(r.root(main).enabled);
        if ok {
            assert!(r.h.find(send::FORM).is_none());
        } else {
            assert!(r.root(w).enabled);
            let msg = r.form(msg_box::FORM);
            assert_eq!(r.root(msg).find(msg_box::MESSAGE).unwrap().caption(), "kaputt");
            r.close(msg, DialogResult::Ok);
            r.close(w, DialogResult::Cancel);
            assert!(r.h.find(send::FORM).is_none());
        }
    }
}

/// The send wizard opens without waiting for gpg; the keys come to its PGP page when gpg has
/// answered.
#[test]
fn send_wizard_opens_before_gpg_has_answered() {
    use crate::app::sendfile_dlg::PgpKeys;
    use std::sync::{Condvar, Mutex};
    static GATE: Mutex<bool> = Mutex::new(false);
    static OPENED: Condvar = Condvar::new();
    fn slow_gpg() -> PgpKeys {
        let mut open = GATE.lock().unwrap();
        while !*open {
            open = OPENED.wait(open).unwrap();
        }
        PgpKeys {
            info: Some("gpg (GnuPG) 2.4".into()),
            keys: Some(vec![
                ("Erika <erika@example.org>".into(), "AAAA".into()),
                ("Max <max@example.org>".into(), "BBBB".into()),
            ]),
        }
    }
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.app.ui.ask_gpg = slow_gpg;
    r.app.config.extended.pgp.key = "BBBB".into();
    // gpg has not answered: the wizard is open all the same, as without gpg
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    ui::set_checked(r.root(w), send::SEND_FILES, false);
    ui::set_checked(r.root(w), send::SEND_TEXT, true);
    r.click(w, send::SEND_TEXT);
    r.event(main, AppEvent::Wake);
    assert!(!ui::enabled(r.root(w), send::PGP_SIGN));
    assert!(ui::list_items(r.root(w), send::PGP_KEY).is_empty());
    *GATE.lock().unwrap() = true;
    OPENED.notify_all();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !ui::enabled(r.root(w), send::PGP_SIGN) && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(5));
        r.event(main, AppEvent::Wake);
    }
    assert!(ui::enabled(r.root(w), send::PGP_SIGN), "text may be signed");
    assert_eq!(r.root(w).find(send::PGP_INFO).unwrap().caption(), "gpg (GnuPG) 2.4");
    assert_eq!(ui::list_items(r.root(w), send::PGP_KEY).len(), 2);
    assert_eq!(r.root(w).find(send::PGP_KEY).unwrap().selected(), Some(1));
}

/// The connection ends while a text is signed: nothing is sent, so the wizard says so and
/// stays open with the text.
#[test]
fn send_wizard_stays_open_when_the_connection_has_gone() {
    use crate::app::sendfile_dlg::Made;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.connect(1, "DB0XYZ");
    let main = r.main;
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    ui::set_text(r.root(w), send::TEXT, "Hallo");
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let mut wait = Some(wait);
    let app = &mut r.app;
    r.h.event(w, AppEvent::Wake, &mut |cx, _| {
        let wait = wait.take().unwrap();
        app.start_signing(cx, w, move || {
            let _ = wait.recv();
            Made::Text(Ok(text_file()))
        });
        Flow::Continue
    });
    r.core(CoreEvent::Channel {
        info: ChannelInfo {
            channel: ch(1),
            status: ConnStatus::Disconnected,
            ..ChannelInfo::default()
        },
    });
    go.send(()).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while r.app.ui.signing.is_some() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(5));
        r.event(main, AppEvent::Wake);
    }
    assert!(r.app.ui.signing.is_none());
    assert!(r.h.find(send::FORM).is_some(), "the wizard stays open");
    let msg = r.form(msg_box::FORM);
    assert_eq!(
        r.root(msg).find(msg_box::MESSAGE).unwrap().caption(),
        "Der Kanal ist nicht verbunden."
    );
    r.close(msg, DialogResult::Ok);
    assert_eq!(ui::text(r.root(w), send::TEXT), "Hallo");
}

/// The same for files: none counts as sent, they stay in the list.
#[test]
fn send_wizard_keeps_the_files_when_the_connection_has_gone() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-gone");
    let (a, b) = (dir.join("eins.bin"), dir.join("zwei.bin"));
    std::fs::write(&a, b"1").unwrap();
    std::fs::write(&b, b"2").unwrap();
    r.calls.borrow_mut().files = vec![a.clone(), b.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    let listed = ui::list_items(r.root(w), send::FILES);
    assert_eq!(listed.len(), 2);
    // not connected (the button is disabled then; the connection may also end in between)
    r.click(w, send::DONE);
    let msg = r.form(msg_box::FORM);
    assert_eq!(
        r.root(msg).find(msg_box::MESSAGE).unwrap().caption(),
        "Der Kanal ist nicht verbunden."
    );
    r.close(msg, DialogResult::Ok);
    assert!(r.h.find(msg_box::FORM).is_none(), "one message, not one per file");
    assert!(r.h.find(send::FORM).is_some());
    assert_eq!(ui::list_items(r.root(w), send::FILES), listed);
    let _ = std::fs::remove_dir_all(dir);
}

/// Files whose names differ only in case are two files where the system tells them apart,
/// and one file listed once where it does not.
#[test]
fn send_wizard_tells_files_apart_as_the_system_does() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-case");
    let (upper, lower) = (dir.join("A.txt"), dir.join("a.txt"));
    std::fs::write(&upper, b"1").unwrap();
    std::fs::write(&lower, b"22").unwrap();
    r.calls.borrow_mut().files = vec![upper.clone(), lower.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    // picked again: nothing new
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    let files: Vec<PathBuf> = r
        .app
        .dialogs
        .get_mut::<crate::app::sendfile_dlg::SendDialog>(w)
        .unwrap()
        .files
        .iter()
        .map(|e| e.path.clone())
        .collect();
    if cfg!(windows) {
        assert_eq!(files, [upper]);
    } else {
        assert_eq!(files.len(), 2, "{files:?}");
        assert!(files.contains(&upper) && files.contains(&lower), "{files:?}");
    }
    assert_eq!(ui::list_items(r.root(w), send::FILES).len(), files.len());
    let _ = std::fs::remove_dir_all(dir);
}

/// A file that cannot be opened is asked about, one message per file: "Ja" tries it again,
/// "Nein" leaves it out (and the dialog closes as nothing failed).
#[test]
fn send_wizard_asks_again_for_a_file_that_cannot_be_opened() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-errors");
    let (a, b) = (dir.join("eins.bin"), dir.join("zwei.bin"));
    std::fs::write(&a, b"1").unwrap();
    std::fs::write(&b, b"2").unwrap();
    r.calls.borrow_mut().files = vec![a.clone(), b.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    std::fs::remove_file(&a).unwrap();
    std::fs::remove_file(&b).unwrap();
    r.connect(1, "DB0XYZ");
    r.click(w, send::DONE);
    let question = |r: &mut Rig| {
        let msg = r.form(msg_box::FORM);
        let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
        assert_eq!(text, "Datei konnte nicht geöffnet werden. Noch einmal versuchen?");
        assert_eq!(r.root(msg).caption(), "Fehler");
        msg
    };
    // still missing: asked again
    let msg = question(&mut r);
    r.close(msg, DialogResult::Yes);
    let msg = question(&mut r);
    // there now: queued, the next file is asked about
    std::fs::write(&a, b"1").unwrap();
    r.close(msg, DialogResult::Yes);
    let msg = question(&mut r);
    assert!(r.h.find(send::FORM).is_some());
    r.close(msg, DialogResult::No);
    assert!(r.h.find(msg_box::FORM).is_none());
    assert!(r.h.find(send::FORM).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn send_wizard_starts_with_the_bin_mode_of_the_connection() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core(CoreEvent::Channel {
        info: ChannelInfo {
            channel: ch(1),
            status: ConnStatus::Connected,
            call: "DB0XYZ".into(),
            bin_mode: Some(paxcore::BinaryProtocol::Didadit),
            ..ChannelInfo::default()
        },
    });
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    assert!(ui::checked(r.root(w), send::PROTOCOL_DIDADIT));
    assert!(!ui::checked(r.root(w), send::PROTOCOL_AUTOBIN));
    assert_eq!(r.root(w).find(send::PROTOCOL_HEADING).unwrap().caption(), "Didadit");
}

#[test]
fn send_wizard_text_and_templates() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    ui::set_checked(r.root(w), send::SEND_FILES, false);
    ui::set_checked(r.root(w), send::SEND_TEXT, true);
    r.click(w, send::SEND_TEXT);
    assert!(ui::checked(r.root(w), send::PROTOCOL_TEXT));
    assert!(!ui::enabled(r.root(w), send::PROTOCOL_DIDADIT));
    r.click(w, send::NEXT);
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::TEXT_PAGE);
    // Zeilenumbruch: the text wraps in the field, with the vertical bar only
    let memo = |r: &mut Rig| match &r.root(w).find(send::TEXT).unwrap().kind {
        Kind::Edit(e) => (e.word_wrap, e.scroll_bars),
        k => panic!("{k:?}"),
    };
    assert_eq!(memo(&mut r), (true, ScrollBars::Vertical));
    ui::set_checked(r.root(w), send::TEXT_WORD_WRAP, false);
    r.click(w, send::TEXT_WORD_WRAP);
    assert_eq!(memo(&mut r), (false, ScrollBars::Both));
    ui::set_text(r.root(w), send::TEXT, "Hallo");
    r.event(w, AppEvent::Control(Event::Change(send::TEXT.into())));
    // closing asks before the text is lost: Cancel (Click, then its DialogResult) ...
    r.click(w, send::CANCEL);
    r.close(w, DialogResult::Cancel);
    let msg = r.form(msg_box::FORM);
    assert_eq!(
        r.root(msg).find(msg_box::MESSAGE).unwrap().caption(),
        "Texteingabe wirklich abbrechen?"
    );
    r.close(msg, DialogResult::No);
    assert!(r.h.find(send::FORM).is_some());
    // ... and the frame's [X] or Alt+F4
    r.close(w, DialogResult::Cancel);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::No);
    assert!(r.h.find(send::FORM).is_some());

    // the mailbox texts and their templates
    r.click(w, send::NEXT);
    ui::set_checked(r.root(w), send::SEND_TEXT_AFTER, true);
    r.click(w, send::SEND_TEXT_AFTER);
    assert!(ui::enabled(r.root(w), send::TEMPLATES_AFTER));
    r.click(w, send::TEMPLATES_AFTER);
    r.click(w, &format!("{}1", send::TEMPLATE_AFTER_PREFIX));
    assert_eq!(ui::text(r.root(w), send::TEXT_AFTER), "NNNN\n");
    r.click(w, &format!("{}{}", send::TEMPLATE_AFTER_PREFIX, send::TEMPLATE_EDIT));
    let t = r.form(templates::FORM);
    // the help on the placeholders, the first template selected and shown
    let rich = &r.root(t).find(templates::HELP).unwrap().kind;
    let Kind::Edit(e) = rich else { panic!("an edit") };
    let mut runs = e.rich_text.as_ref().unwrap().paras.iter().flat_map(|p| &p.runs);
    assert!(runs.any(|r| r.text.contains("%o")));
    let lv = r.root(t).find_list(templates::TEMPLATES).unwrap();
    assert_eq!(lv.rows.len(), 4);
    assert_eq!(widgets::lists::selected_row(lv), Some(0));
    assert_eq!(lv.rows[1].cells[0], "NNNN ");
    let first = r.app.config.templates.send_text_after.items[0].replace("\r\n", "\n");
    assert_eq!(ui::text(r.root(t), templates::TEXT), first);
    assert!(ui::enabled(r.root(t), templates::TEXT));
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        r.root(t)
            .render(&fonts)
            .save_png(std::path::Path::new(&dir).join("templates.png"))
            .unwrap();
    }
    // removing a template selects the one that moves up into its place, or the one before
    // when the last one goes
    let items = r.app.config.templates.send_text_after.items.clone();
    for (select, selected, shown) in [(1, 1, 2), (2, 1, 2)] {
        let lv = r.root(t).find_list_mut(templates::TEMPLATES).unwrap();
        widgets::lists::select_row(lv, Some(select));
        r.event(t, AppEvent::Control(Event::Change(templates::TEMPLATES.into())));
        r.click(t, templates::REMOVE);
        let lv = r.root(t).find_list(templates::TEMPLATES).unwrap();
        assert_eq!(widgets::lists::selected_row(lv), Some(selected));
        assert_eq!(ui::text(r.root(t), templates::TEXT), items[shown].replace("\r\n", "\n"));
        assert!(ui::enabled(r.root(t), templates::TEXT));
    }
    assert_eq!(r.root(t).find_list(templates::TEMPLATES).unwrap().rows.len(), 2);
    // an empty template is not kept
    r.click(t, templates::ADD);
    r.click(t, templates::ADD);
    ui::set_text(r.root(t), templates::TEXT, "73 de TEST1");
    r.event(t, AppEvent::Control(Event::Change(templates::TEXT.into())));
    r.close(t, DialogResult::Ok);
    assert_eq!(
        r.app.config.templates.send_text_after.items.last().map(String::as_str),
        Some("73 de TEST1")
    );
    assert_eq!(r.app.config.templates.send_text_after.items.len(), 3);

    r.click(w, send::CANCEL);
    r.close(w, DialogResult::Cancel);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert!(r.h.find(send::FORM).is_none());
}

/// The part selection: Space and the right button on a caption toggle all selected parts.
#[test]
fn parts_selection_toggles_the_selected_parts() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let mut f = r.forms.load(parts::FORM, &fonts).unwrap();
    f.window_mut().unwrap().key_preview = true;
    if let Some(lv) = f.find_list_mut(parts::PARTS) {
        lv.rows = (1..=4)
            .map(|n| {
                let mut row = widgets::lists::Row::new([format!("Teil {n:03}")]);
                row.check = widgets::lists::RowCheck::Checked;
                row.selected = n == 2 || n == 3;
                row
            })
            .collect();
    }
    let p = r.h.open(f);
    r.app.dialogs.add(p, crate::app::sendfile_dlg::PartsDialog { owner: p, file: 0 });
    r.root(p).layout(&fonts);
    assert!(r.h.set_focus(p, parts::PARTS));
    let states = |r: &mut Rig| -> Vec<bool> {
        let rows = &r.root(p).find_list(parts::PARTS).unwrap().rows;
        rows.iter().map(|x| x.check.is_checked()).collect()
    };
    let none = Mods::default();
    assert_eq!(r.event(p, AppEvent::KeyDown(Key::Space, none)), Flow::UsedUp);
    assert_eq!(states(&mut r), [true, false, false, true]);
    // one of them unchecked: both checked
    r.root(p).find_list_mut(parts::PARTS).unwrap().rows[1].check =
        widgets::lists::RowCheck::Checked;
    r.event(p, AppEvent::KeyDown(Key::Space, none));
    assert_eq!(states(&mut r), [true; 4]);

    // the right button on the caption of the third part, then right of it
    let lv = r.root(p).find(parts::PARTS).unwrap();
    let rect = lv.rect;
    let Kind::ListView(view) = &lv.kind else { panic!("a list view") };
    let label = |x: i32, y: i32| {
        widgets::lists::listview_label_at(
            view,
            &view.list,
            rect,
            &lv.face(&fonts),
            &fonts.assets(),
            x,
            y,
        )
    };
    let (x, y) = (rect.x..rect.right())
        .flat_map(|x| (rect.y..rect.bottom()).map(move |y| (x, y)))
        .find(|&(x, y)| label(x, y) == Some(2))
        .expect("caption of part 3");
    let beside = (x..rect.right()).find(|&bx| label(bx, y).is_none()).unwrap() + 20;
    let right = |x, y| AppEvent::Control(Event::RightMouseDown(parts::PARTS.into(), x, y));
    r.event(p, right(x + 2, y));
    assert_eq!(states(&mut r), [true, false, false, true]);
    r.event(p, right(beside, y));
    assert_eq!(states(&mut r), [true, false, false, true]);
}

#[test]
fn dropped_files_open_the_send_wizard() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("drop");
    let a = dir.join("a.txt");
    std::fs::write(&a, "a").unwrap();
    let sub = dir.join("sub");
    std::fs::create_dir_all(sub.join(".git")).unwrap();
    std::fs::write(sub.join("b.txt"), "b").unwrap();
    std::fs::write(sub.join(".git").join("c.txt"), "c").unwrap();
    let main = r.main;
    let drop = |r: &mut Rig, files: Vec<PathBuf>, target: &str| {
        r.event(main, AppEvent::DroppedFiles { files, target: Some(target.into()) });
    };
    // not connected: nothing happens
    drop(&mut r, vec![a.clone()], &button_name(2));
    assert!(r.h.find(send::FORM).is_none());
    // on the button of a connected channel: it becomes current, its wizard sends the files
    r.connect(2, "DB0XYZ");
    drop(&mut r, vec![a.clone(), sub.clone()], &button_name(2));
    assert_eq!(r.app.model.active, 2);
    let w = r.form(send::FORM);
    let s = |p: &Path| p.to_string_lossy().to_string();
    assert_eq!(ui::list_items(r.root(w), send::FILES), vec![s(&a), s(&sub.join("b.txt"))]);
    assert!(!ui::enabled(r.root(w), send::SEND_TEXT));
    assert!(ui::enabled(r.root(w), send::DONE));
    // the file page is skipped
    r.click(w, send::NEXT);
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::OPTIONS_PAGE);
    // on the console: added to the open wizard, each file once
    drop(&mut r, vec![a.clone(), sub.join(".git").join("c.txt")], &console_name(2));
    assert_eq!(r.h.names().iter().filter(|n| *n == send::FORM).count(), 1);
    assert_eq!(ui::list_items(r.root(w), send::FILES).len(), 3);
    // elsewhere: not taken
    drop(&mut r, vec![dir.join("x")], main_win::STATUS_BAR);
    assert_eq!(ui::list_items(r.root(w), send::FILES).len(), 3);
    let _ = std::fs::remove_dir_all(dir);
}

/// Weiter and Zurück focus the first control of the page; the mailbox text boxes focus their
/// memos, which (like the list of parts) have the button face's colour while off; F11 goes to
/// the main window.
#[test]
fn send_wizard_focus_colours_and_f11() {
    use widgets::color;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-focus");
    let a = dir.join("a.bin");
    std::fs::write(&a, b"1").unwrap();
    r.calls.borrow_mut().files = vec![a.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    let focused = |r: &mut Rig, n: &str| r.root(w).find(n).unwrap().ui.focused;
    let colour = |r: &mut Rig, n: &str| r.root(w).find(n).unwrap().color;
    r.click(w, send::NEXT);
    let first = crate::dialogs::first_tab_stop(r.root(w), send::FILES_PAGE).unwrap();
    assert!(focused(&mut r, &first), "{first}");
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    assert_eq!(colour(&mut r, send::TEXT_AFTER), color::BTN_FACE);
    assert_eq!(colour(&mut r, send::PARTS), color::BTN_FACE);
    ui::set_checked(r.root(w), send::SEND_TEXT_AFTER, true);
    r.click(w, send::SEND_TEXT_AFTER);
    assert!(focused(&mut r, send::TEXT_AFTER));
    assert_eq!(colour(&mut r, send::TEXT_AFTER), color::WINDOW);
    ui::set_checked(r.root(w), send::SPLIT, true);
    r.click(w, send::SPLIT);
    assert_eq!(colour(&mut r, send::PARTS), color::WINDOW);
    r.click(w, send::BACK);
    assert!(focused(&mut r, &first));
    // F11: to the last mailbox list, the main window to the front with its console focused
    r.h.take_fronted();
    assert_eq!(r.event(w, AppEvent::KeyDown(Key::F(11), Mods::default())), Flow::UsedUp);
    let main = r.main;
    let console = console_name(r.app.model.active);
    assert!(r.root(main).find(&console).unwrap().ui.focused);
    assert!(r.h.take_fronted().contains(&main));
    let _ = std::fs::remove_dir_all(dir);
}

/// Entfernen in the templates dialog leaves the focus on the list.
#[test]
fn templates_remove_focuses_the_list() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, &format!("{}{}", send::TEMPLATE_AFTER_PREFIX, send::TEMPLATE_EDIT));
    let t = r.form(templates::FORM);
    assert!(r.h.set_focus(t, templates::TEXT));
    r.click(t, templates::REMOVE);
    assert!(r.root(t).find(templates::TEMPLATES).unwrap().ui.focused);
}
