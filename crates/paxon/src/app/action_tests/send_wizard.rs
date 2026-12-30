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
    portable::fs::write(&a, vec![7u8; 40 * 1024]).unwrap();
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
    let _ = portable::fs::remove_dir_all(dir);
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
        let end = portable::time::Instant::now() + std::time::Duration::from_secs(10);
        while r.app.ui.signing.is_some() && portable::time::Instant::now() < end {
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
    let end = portable::time::Instant::now() + std::time::Duration::from_secs(10);
    while !ui::enabled(r.root(w), send::PGP_SIGN) && portable::time::Instant::now() < end {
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
    let end = portable::time::Instant::now() + std::time::Duration::from_secs(10);
    while r.app.ui.signing.is_some() && portable::time::Instant::now() < end {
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
    portable::fs::write(&a, b"1").unwrap();
    portable::fs::write(&b, b"2").unwrap();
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
    let _ = portable::fs::remove_dir_all(dir);
}

/// Files whose names differ only in case are two files where the system tells them apart,
/// and one file listed once where it does not.
#[test]
fn send_wizard_tells_files_apart_as_the_system_does() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-case");
    let (upper, lower) = (dir.join("A.txt"), dir.join("a.txt"));
    portable::fs::write(&upper, b"1").unwrap();
    portable::fs::write(&lower, b"22").unwrap();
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
    let _ = portable::fs::remove_dir_all(dir);
}

/// A file that cannot be opened is asked about, one message per file: "Ja" tries it again,
/// "Nein" leaves it out (and the dialog closes as nothing failed).
#[test]
fn send_wizard_asks_again_for_a_file_that_cannot_be_opened() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-errors");
    let (a, b) = (dir.join("eins.bin"), dir.join("zwei.bin"));
    portable::fs::write(&a, b"1").unwrap();
    portable::fs::write(&b, b"2").unwrap();
    r.calls.borrow_mut().files = vec![a.clone(), b.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    portable::fs::remove_file(&a).unwrap();
    portable::fs::remove_file(&b).unwrap();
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
    portable::fs::write(&a, b"1").unwrap();
    r.close(msg, DialogResult::Yes);
    let msg = question(&mut r);
    assert!(r.h.find(send::FORM).is_some());
    r.close(msg, DialogResult::No);
    assert!(r.h.find(msg_box::FORM).is_none());
    assert!(r.h.find(send::FORM).is_none());
    let _ = portable::fs::remove_dir_all(dir);
}

/// The core has written a correction file: it goes out only after Yes, which is not the default
/// button, and only to the station that asked for it.
#[test]
fn a_correction_file_is_sent_only_after_yes() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let told = |name: &str| CoreEvent::CorrectionFile {
        channel: ch(1),
        name: name.into(),
        lines: 3,
        file: format!("/home/pi/Downloads/{name}.cor"),
    };
    let sent = |r: &Rig| -> Vec<paxcore::SendFile> {
        let sent = r.core.take_sent().into_iter();
        sent.filter_map(|c| match c {
            Command::SendFile { file, .. } => Some(file),
            _ => None,
        })
        .collect()
    };
    r.connect(1, "DL1ABC");
    r.core(told("a"));
    r.core(told("b"));
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains("DL1ABC") && text.contains("a.cor"), "{text}");
    let default = |r: &mut Rig, i| match &r.root(msg).find(&msg_box::button(i)).unwrap().kind {
        Kind::Button(b) => b.default,
        _ => false,
    };
    assert!(!default(&mut r, 0) && default(&mut r, 1));
    r.close(msg, DialogResult::No);
    assert!(sent(&r).is_empty());
    // the second waited for the first
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    let files = sent(&r);
    assert!(
        matches!(&files[..], [f] if f.protocol == paxcore::SendProtocol::Text
            && matches!(&f.source, paxcore::SendSource::File { path, .. } if path.ends_with("b.cor"))),
        "{files:?}"
    );
    // another station on the channel by the time of the answer
    r.core(told("c"));
    let msg = r.form(msg_box::FORM);
    r.connect(1, "DB0XYZ");
    r.close(msg, DialogResult::Yes);
    assert!(sent(&r).is_empty() && r.h.find(msg_box::FORM).is_none());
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
        let (face, assets) = (lv.face(&fonts), fonts.assets());
        widgets::lists::ListViewAt { lv: view, r: rect, face: &face, assets: &assets }
            .label_at(&view.list, x, y)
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
fn files_dropped_on_the_send_wizard() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("drop-wizard");
    let (a, b) = (dir.join("a.txt"), dir.join("b.txt"));
    for f in [&a, &b] {
        portable::fs::write(f, "x").unwrap();
    }
    r.connect(2, "DB0XYZ");
    r.app.model.active = 2;
    r.menu(main_win::SEND_ITEM);
    r.app.model.active = 1;
    let w = r.form(send::FORM);
    let page = |r: &mut Rig| r.root(w).find(send::PAGES).unwrap().active_page_name().to_string();
    assert_eq!(page(&mut r), send::START_PAGE);
    // wherever they are dropped, also where the place is not known
    for (file, target) in [(&a, None), (&b, Some(send::FILES.to_string()))] {
        assert_eq!(r.event(w, AppEvent::DragOver { target: target.clone() }), Flow::TakeDrop);
        r.event(w, AppEvent::DroppedFiles { files: vec![file.clone()], target });
        assert_eq!(page(&mut r), send::FILES_PAGE);
    }
    let s = |p: &Path| p.to_string_lossy().to_string();
    assert_eq!(ui::list_items(r.root(w), send::FILES), vec![s(&a), s(&b)]);
    assert!(ui::enabled(r.root(w), send::DONE) && ui::enabled(r.root(w), send::BACK));
    // the wizard is of channel 2, whatever channel is shown
    assert_eq!(r.app.model.active, 1);
    // text goes onto the page for it
    r.event(w, AppEvent::DroppedText { text: "Hallo".into(), target: None });
    assert_eq!(ui::text(r.root(w), send::TEXT), "Hallo");
    assert_eq!(page(&mut r), send::TEXT_PAGE);
    let _ = portable::fs::remove_dir_all(dir);
}

#[test]
fn dropped_files_open_the_send_wizard() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("drop");
    let a = dir.join("a.txt");
    portable::fs::write(&a, "a").unwrap();
    let sub = dir.join("sub");
    portable::fs::create_dir_all(sub.join(".git")).unwrap();
    portable::fs::write(sub.join("b.txt"), "b").unwrap();
    portable::fs::write(sub.join(".git").join("c.txt"), "c").unwrap();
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
    let _ = portable::fs::remove_dir_all(dir);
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
    portable::fs::write(&a, b"1").unwrap();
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
    let _ = portable::fs::remove_dir_all(dir);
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

/// Events until `done`, for what a thread of the program works out.
#[track_caller]
fn wait(r: &mut Rig, done: impl Fn(&mut Rig) -> bool) {
    let main = r.main;
    let end = portable::time::Instant::now() + std::time::Duration::from_secs(20);
    while !done(r) {
        assert!(
            portable::time::Instant::now() < end,
            "too long: {}",
            std::panic::Location::caller()
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        r.event(main, AppEvent::Wake);
    }
}

/// The files a wizard has sent through an upload: the names, the contents, the source the
/// core is told in the end.
fn uploaded(r: &mut Rig) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for c in r.core.take_sent() {
        if let Command::Upload { request, name, offset, data, last, .. } = c {
            assert!(offset == 0 && last, "one piece");
            let path = format!("/uploads/{name}");
            files.push((name, data));
            r.core(CoreEvent::Uploaded { request, path, error: String::new() });
        }
    }
    files
}

/// A picture of the list is sent smaller, the file itself stays as it is; one of the
/// clipboard gets into the list, too.
#[test]
fn a_picture_is_sent_smaller() {
    use crate::forms::message_box::id as msg_box;
    use crate::forms::send_file_picture::id as picture;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("picture");
    let photo = dir.join("Foto.png");
    let pixels = image::RgbImage::from_fn(1200, 900, |x, y| {
        image::Rgb([(x / 5) as u8, (y / 4) as u8, ((x ^ y) % 256) as u8])
    });
    pixels.save(&photo).unwrap();
    let original = portable::fs::read(&photo).unwrap();
    let text = dir.join("a.txt");
    portable::fs::write(&text, "x").unwrap();
    r.calls.borrow_mut().files = vec![photo.clone(), text.clone()];
    r.connect(1, "DB0XYZ");
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    let select = |r: &mut Rig, name: &str| {
        let i = ui::list_items(r.root(w), send::FILES).iter().position(|f| f.ends_with(name));
        if let Kind::ListBox(lb) = &mut r.root(w).find_mut(send::FILES).unwrap().kind {
            lb.list.marked = i.into_iter().collect();
        }
        r.event(w, AppEvent::Control(Event::Change(send::FILES.into())));
        ui::enabled(r.root(w), send::SHRINK_PICTURE)
    };
    assert!(!select(&mut r, "a.txt"));
    assert!(select(&mut r, "Foto.png"));
    r.click(w, send::SHRINK_PICTURE);
    let d = r.form(picture::FORM);
    assert!(!ui::enabled(r.root(d), picture::OK));
    wait(&mut r, |r| ui::enabled(r.root(d), picture::OK));
    let caption = |r: &mut Rig, f, n: &str| r.root(f).find(n).unwrap().caption().to_string();
    assert_eq!(caption(&mut r, d, picture::ORIGINAL), "Foto.png: 1200 x 900 Pixel");
    assert!(caption(&mut r, d, picture::RESULT).starts_with("640 x 480 Pixel, "));
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        r.root(d).render(&fonts).save_png(Path::new(&dir).join("picture.png")).unwrap();
    }
    // smaller still
    crate::controls::set_selected(r.root(d), picture::EDGE, Some(1));
    r.event(d, AppEvent::Control(Event::Change(picture::EDGE.into())));
    assert!(!ui::enabled(r.root(d), picture::OK));
    wait(&mut r, |r| ui::enabled(r.root(d), picture::OK));
    assert!(caption(&mut r, d, picture::RESULT).starts_with("320 x 240 Pixel, "));
    r.click(d, picture::OK);
    assert!(r.h.find(picture::FORM).is_none());
    assert_eq!(r.app.config.run.history.sending.picture_edge, 320);

    // the clipboard: empty, then a picture
    r.click(w, send::PASTE_PICTURE);
    let m = r.form(msg_box::FORM);
    r.close(m, DialogResult::Ok);
    r.calls.borrow_mut().clipboard_image = Some((2, 1, vec![9, 9, 9, 255, 0, 0, 0, 0]));
    r.click(w, send::PASTE_PICTURE);
    let d = r.form(picture::FORM);
    wait(&mut r, |r| ui::enabled(r.root(d), picture::OK));
    r.click(d, picture::OK);
    let items = ui::list_items(r.root(w), send::FILES);
    assert_eq!(items.len(), 3);
    assert!(items.iter().any(|i| i.starts_with("Bild 20") && i.ends_with(".jpg")), "{items:?}");
    // it can be made anew
    assert!(select(&mut r, ".jpg"));
    r.click(w, send::SHRINK_PICTURE);
    let d = r.form(picture::FORM);
    wait(&mut r, |r| ui::enabled(r.root(d), picture::OK));
    r.close(d, DialogResult::Cancel);

    r.core.take_sent();
    r.click(w, send::DONE);
    let mut files = Vec::new();
    let end = portable::time::Instant::now() + std::time::Duration::from_secs(20);
    while r.h.find(send::FORM).is_some() && portable::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(5));
        let main = r.main;
        r.event(main, AppEvent::Wake);
    }
    let sent = r.core.take_sent();
    let own = |c: &Command| {
        matches!(c, Command::SendFile { file: paxcore::SendFile {
            source: paxcore::SendSource::File { path, .. }, .. }, .. } if *path == text)
    };
    assert_eq!(sent.iter().filter(|c| own(c)).count(), 1, "the text file as it is");
    r.core.sent.lock().unwrap().extend(sent);
    files.extend(uploaded(&mut r));
    files.sort();
    assert_eq!(files.len(), 2);
    assert!(files[0].0.starts_with("Bild 20") && files[1].0 == "Foto.jpg");
    assert_eq!(&files[1].1[..2], [0xFF, 0xD8]);
    // once they are with the core they are queued from there
    let queued = r.core.take_sent().into_iter().filter(|c| {
        matches!(c, Command::SendFile { file: paxcore::SendFile {
            source: paxcore::SendSource::File { path, .. }, .. }, .. }
            if path.starts_with("/uploads"))
    });
    assert_eq!(queued.count(), 2);
    assert!(portable::fs::read(&photo).unwrap() == original, "the file stays as it is");
    portable::fs::remove_dir_all(&dir).unwrap();
}

/// Files go as ZIP where that makes them smaller, with a protocol for any file.
#[test]
fn files_are_packed_if_they_get_smaller() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("zip");
    let (big, small) = (dir.join("Liste.txt"), dir.join("b.bin"));
    portable::fs::write(&big, "DB0XYZ Paxon\r\n".repeat(1000)).unwrap();
    portable::fs::write(&small, [1, 2, 3]).unwrap();
    r.calls.borrow_mut().files = vec![big, small.clone()];
    r.connect(1, "DB0XYZ");
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    ui::set_checked(r.root(w), send::PROTOCOL_AUTOBIN, false);
    ui::set_checked(r.root(w), send::PROTOCOL_TEXT, true);
    r.click(w, send::PROTOCOL_TEXT);
    assert!(!ui::enabled(r.root(w), send::ZIP));
    ui::set_checked(r.root(w), send::PROTOCOL_TEXT, false);
    ui::set_checked(r.root(w), send::PROTOCOL_AUTOBIN, true);
    r.click(w, send::PROTOCOL_AUTOBIN);
    assert!(ui::enabled(r.root(w), send::ZIP));
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    ui::set_checked(r.root(w), send::ZIP, true);
    r.click(w, send::ZIP);
    assert!(r.app.config.run.history.sending.zip);
    r.core.take_sent();
    r.click(w, send::DONE);
    wait(&mut r, |r| r.h.find(send::FORM).is_none());
    let sent = r.core.take_sent();
    let own = sent.iter().any(|c| {
        matches!(c, Command::SendFile { file: paxcore::SendFile {
            source: paxcore::SendSource::File { path, .. }, .. }, .. } if *path == small)
    });
    assert!(own, "{sent:?}");
    r.core.sent.lock().unwrap().extend(sent);
    let files = uploaded(&mut r);
    assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Liste.zip"]);
    assert_eq!(&files[0].1[..4], b"PK\x03\x04");
    portable::fs::remove_dir_all(&dir).unwrap();
}

/// How long the files take: from the last transfer of the connection, else from the radio
/// channel's rate, else not told.
#[test]
fn the_send_wizard_tells_how_long_it_takes() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("time");
    let a = dir.join("a.bin");
    portable::fs::write(&a, vec![7u8; 45_000]).unwrap();
    r.calls.borrow_mut().files = vec![a];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    let size = |r: &mut Rig| r.root(w).find(send::SIZE).unwrap().caption().to_string();
    assert_eq!(size(&mut r), "");
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    assert_eq!(size(&mut r), "44 kB");
    let sound = config::SoundmodemSettings { baudrate: 1200, ..Default::default() };
    r.app.config.devices = vec![config::Device::new(config::DeviceKind::Soundmodem(sound))];
    let port = r.app.model.info(1).unwrap().port;
    r.app.model.ports.devices = vec![port];
    r.connect(1, "DB0XYZ");
    assert_eq!(size(&mut r), "44 kB, etwa 10 min (geschätzt)");
    let progress = |bytes, baud| {
        let p = paxcore::TransferProgress { bytes, baud, total: 9000, ..Default::default() };
        CoreEvent::Transfer { channel: ch(1), progress: Some(p) }
    };
    r.core(progress(500, 9999));
    assert_eq!(size(&mut r), "44 kB, etwa 10 min (geschätzt)");
    r.core(progress(5000, 60));
    assert_eq!(size(&mut r), "44 kB, etwa 1 h 40 min (gemessen: 60 Bit/s)");
    ui::set_checked(r.root(w), send::ZIP, true);
    r.click(w, send::ZIP);
    assert_eq!(size(&mut r), "44 kB, höchstens 1 h 40 min (gemessen: 60 Bit/s)");
    r.core(progress(5000, 90_000));
    assert_eq!(size(&mut r), "44 kB, unter 1 min (gemessen: 90000 Bit/s)");
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        r.root(w).render(&fonts).save_png(Path::new(&dir).join("send.png")).unwrap();
    }
    portable::fs::remove_dir_all(&dir).unwrap();
}

/// YAPP is offered only for a core that sends with it; a file goes as it is, not split.
#[test]
fn send_wizard_offers_yapp_for_a_core_that_knows_it() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    assert!(!r.root(w).find(send::PROTOCOL_YAPP).unwrap().visible);

    let mut r = Rig::new(&fonts);
    let dir = temp_dir("yapp");
    let a = dir.join("a.bin");
    portable::fs::write(&a, b"hello").unwrap();
    r.calls.borrow_mut().files = vec![a.clone()];
    r.connect(1, "DB0XYZ");
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    assert!(r.root(w).find(send::PROTOCOL_YAPP).unwrap().visible);
    for p in [send::PROTOCOL_AUTOBIN, send::PROTOCOL_YAPP] {
        ui::set_checked(r.root(w), p, p == send::PROTOCOL_YAPP);
    }
    r.click(w, send::PROTOCOL_YAPP);
    assert_eq!(r.root(w).find(send::PROTOCOL_HEADING).unwrap().caption(), "YAPP");
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    r.click(w, send::DONE);
    let sent = r.core.sent.lock().unwrap();
    let file = sent.iter().find_map(|c| match c {
        paxcore::Command::SendFile { file, .. } => Some(file),
        _ => None,
    });
    assert_eq!(file.map(|f| f.protocol), Some(paxcore::SendProtocol::Yapp));
}
