//! The send wizard with its templates and the choice of parts. Fertigstellen queues the files
//! on the channel's connection (`App::send_file`); the core makes the jobs.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use crate::sendfile::{self, FileEntry, Options, PgpSign, SendError, SendProtocol};
use paxcore::SendFile;
use widgets::input::Event;
use widgets::lists::{self, Row};
use widgets::widget::{self, DialogResult, Kind, ScrollBars};
use widgets::window::{AppEvent, Context, Flow, FormId};
use widgets::{Control, Face, Rect, color};

use i18n::{send_file as S, tr};

use super::App;
use super::actions::no_answer;
use super::dialogs::Dialog;
use super::dragdrop::Dropped;
use super::ui::{self, Button};
use crate::Forms;
use crate::forms::main::id as main_win;
use crate::forms::send_file::id as send;
use crate::forms::send_file_parts::id as parts;
use crate::forms::send_file_templates::id as templates;

mod parts_dlg;
mod picture_dlg;
mod sending;
mod templates_dlg;

#[cfg(test)]
pub(super) use parts_dlg::PartsDialog;

/// The image of "Vorlagen bearbeiten..." in the main window's image list.
const EDIT_TEMPLATES_IMAGE: usize = 12;

/// The pages of the wizard in their order.
const PAGES: [&str; 5] =
    [send::START_PAGE, send::FILES_PAGE, send::TEXT_PAGE, send::OPTIONS_PAGE, send::PGP_PAGE];

/// A send wizard while it is open.
pub(super) struct SendDialog {
    pub(super) channel: usize,
    /// Closing asks before the typed text is dropped.
    pub(super) ask_close: bool,
    /// The files of the list, in its order (`update_files`).
    pub(super) files: Vec<FileEntry>,
    /// What is sent in place of a file of the list: pictures made smaller, by the list's item.
    pub(super) made: HashMap<String, MadeFile>,
    protocol: SendProtocol,
    /// There is something to send.
    done: bool,
    /// The fingerprints of the PGP key list; None without GnuPG (and until it has answered).
    pgp_keys: Option<Vec<String>>,
    /// gpg is being asked for its keys by another thread.
    pgp_asked: Option<mpsc::Receiver<PgpKeys>>,
    /// The files of a Fertigstellen while they are queued.
    sending: Option<Sending>,
}

/// A file made by the program, in memory.
#[derive(Clone)]
pub(super) struct MadeFile {
    /// Its name as it is sent.
    pub(super) name: String,
    pub(super) data: Arc<[u8]>,
    /// The picture of the clipboard it was made of; None: made of the file in the list.
    pub(super) pasted: Option<Arc<image::RgbImage>>,
}

/// What gpg says about itself for the PGP page of the wizard.
pub(super) struct PgpKeys {
    /// The version of gpg, with the error if the keys could not be listed; None without gpg.
    pub(super) info: Option<String>,
    /// The secret keys: what the list shows and the fingerprint. None: not listed.
    pub(super) keys: Option<Vec<(String, String)>>,
}

impl PgpKeys {
    /// Asks the installed gpg. It starts gpg twice and waits for it: not for the UI thread.
    #[cfg_attr(test, allow(dead_code))]
    pub(super) fn ask() -> PgpKeys {
        let Ok(gpg) = services::pgp::Gpg::new() else {
            return PgpKeys { info: None, keys: None };
        };
        let version = gpg.version();
        match gpg.secret_keys() {
            Ok(keys) => PgpKeys {
                info: Some(version),
                keys: Some(keys.into_iter().map(|k| (k.display, k.fingerprint)).collect()),
            },
            Err(e) => {
                let e = crate::pgpcheck::error_text(&e);
                PgpKeys { info: Some(format!("{version}\r{e}")), keys: None }
            }
        }
    }
}

/// What is made for a send: a file's path (as the list shows it) and the file to send or the
/// error, or the typed text to send. Signing waits for gpg (and its passphrase window).
pub(super) enum Made {
    File(String, Result<ToSend, SendError>),
    Text(Result<SendFile, SendError>),
}

/// A file to send, with its name and contents if the program made it.
pub(super) struct ToSend {
    file: SendFile,
    made: Option<(String, Arc<[u8]>)>,
}

/// The files of a Fertigstellen, one after the other: a message about one waits for its
/// answer before the next follows (Delphi's messages were modal).
pub(super) struct Sending {
    files: VecDeque<FileEntry>,
    opts: Options,
    /// Files go as ZIP if that makes them smaller.
    zip: bool,
    /// The files queued, as the list shows them.
    sent: Vec<String>,
    /// A file was refused or failed: the dialog stays open with the files not sent.
    failed: bool,
    /// The file that could not be opened while the user is asked whether to try again.
    retry: Option<FileEntry>,
}

/// Moves the focus of the event's form to `name` if it can take it (shown and enabled).
fn focus(cx: &mut Context, name: &str) -> bool {
    let id = cx.form();
    cx.set_focus(id, name)
}

/// An edit or list in the colour of its state: the window's when enabled, the button face's
/// when not (as Delphi switched clWindow and clBtnFace).
fn state_color(root: &mut Control, name: &str, on: bool) {
    if let Some(c) = root.find_mut(name) {
        c.color = if on { color::WINDOW } else { color::BTN_FACE };
    }
}

/// A send wizard's files or text being signed by another thread.
pub(super) struct Signing {
    /// The send wizard.
    form: FormId,
    rx: mpsc::Receiver<Made>,
    /// The forms that take no input until the end.
    disabled: Vec<FormId>,
}

impl Signing {
    /// Form `id` takes no mouse input (its root disabled) until the signing ends.
    fn disable(&mut self, cx: &mut Context, id: FormId) {
        if let Some(root) = cx.get(id)
            && root.enabled
        {
            root.enabled = false;
            self.disabled.push(id);
        }
    }
}

impl Dialog for SendDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let id = cx.form();
        let flow = app.send_dialog(forms, cx, self, event);
        app.update_send_dialog(cx, id, self);
        flow
    }

    fn key(
        &mut self,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        key: widgets::input::Key,
        mods: widgets::input::Mods,
    ) -> Option<Flow> {
        app.send_key(cx, key, mods)
    }
}

/// Where control `name` is in its form.
fn abs_rect(c: &Control, name: &str) -> Option<Rect> {
    for ch in &c.children {
        if ch.name == name {
            return Some(ch.rect);
        }
        if let Some(r) = abs_rect(ch, name) {
            return Some(r.offset(ch.rect.x, ch.rect.y));
        }
    }
    None
}

impl SendDialog {
    fn protocol_of(root: &Control) -> SendProtocol {
        if ui::checked(root, send::PROTOCOL_TEXT) {
            SendProtocol::Text
        } else if ui::checked(root, send::PROTOCOL_DIDADIT) {
            SendProtocol::Didadit
        } else if ui::checked(root, send::PROTOCOL_7PLUS) {
            SendProtocol::SevenPlus
        } else if ui::checked(root, send::PROTOCOL_GOTEXT) {
            SendProtocol::GoText
        } else if ui::checked(root, send::PROTOCOL_YAPP) {
            SendProtocol::Yapp
        } else {
            SendProtocol::AutoBin
        }
    }

    /// Which pages Weiter and Zurück stop at.
    fn page_enabled(root: &Control, page: &str) -> bool {
        match page {
            send::FILES_PAGE => {
                ui::checked(root, send::SEND_FILES) && ui::enabled(root, send::FILES_PAGE)
            }
            send::TEXT_PAGE => {
                ui::checked(root, send::SEND_TEXT) && ui::enabled(root, send::TEXT_PAGE)
            }
            _ => true,
        }
    }

    fn active_page(root: &Control) -> usize {
        let page = root
            .find(send::PAGES)
            .map(Control::active_page_name)
            .filter(|p| !p.is_empty())
            .unwrap_or(send::START_PAGE);
        PAGES.iter().position(|p| *p == page).unwrap_or(0)
    }

    fn set_page(root: &mut Control, i: usize) {
        if let Some(pc) = root.find_mut(send::PAGES) {
            pc.set_active_page(PAGES[i]);
        }
    }

    /// A protocol chosen: its heading and description.
    fn protocol_click(&mut self, root: &mut Control) {
        self.protocol = Self::protocol_of(root);
        let (heading, desc) = match self.protocol {
            SendProtocol::Text => ("Text", tr!(S::DESC_TEXT)),
            SendProtocol::Didadit => ("Didadit", tr!(S::DESC_DIDADIT)),
            SendProtocol::SevenPlus => ("7Plus", tr!(S::DESC_7PLUS)),
            SendProtocol::GoText => ("GoText", tr!(S::DESC_GOTEXT)),
            SendProtocol::Yapp => ("YAPP", tr!(S::DESC_YAPP)),
            SendProtocol::AutoBin => ("AutoBin", tr!(S::DESC_AUTO_BIN)),
        };
        ui::set_caption(root, send::PROTOCOL_HEADING, heading);
        ui::set_caption(root, send::PROTOCOL_INFO, desc);
        self.pgp_enabled(root, self.protocol == SendProtocol::Text);
    }

    /// The PGP controls on or off (on only with GnuPG).
    fn pgp_enabled(&self, root: &mut Control, on: bool) {
        let on = on && self.pgp_keys.is_some();
        ui::set_enabled(root, send::PGP_SIGN, on);
        let b = on && ui::checked(root, send::PGP_SIGN);
        for n in [
            send::PGP_KEY_LABEL,
            send::PGP_KEY,
            send::PGP_PASSPHRASE_NOTE,
            send::PGP_COMMENT_LABEL,
            send::PGP_COMMENT,
        ] {
            ui::set_enabled(root, n, b);
        }
    }

    /// gpg has answered: its version and its keys on the PGP page, the key `selected` (a
    /// fingerprint) chosen, else the first; the PGP controls as the protocol allows them.
    fn show_pgp(&mut self, root: &mut Control, pgp: PgpKeys, selected: &str) {
        match pgp.info {
            Some(info) => ui::set_caption(root, send::PGP_INFO, &info),
            None => ui::set_caption(root, send::PGP_INFO, tr!(S::NEED_PGP)),
        }
        if let Some(keys) = pgp.keys {
            if let Some(c) = root.find_mut(send::PGP_KEY) {
                let names: Vec<&str> = keys.iter().map(|(name, _)| name.as_str()).collect();
                let i = keys
                    .iter()
                    .position(|(_, fingerprint)| fingerprint == selected)
                    .or((!keys.is_empty()).then_some(0));
                c.set_items(&names, i);
            }
            self.pgp_keys = Some(keys.into_iter().map(|(_, fingerprint)| fingerprint).collect());
        }
        self.pgp_enabled(root, self.protocol == SendProtocol::Text);
    }

    /// Files or text chosen.
    fn send_kind(&mut self, root: &mut Control, text: bool) {
        // typed text goes as text only
        let others = [
            send::PROTOCOL_AUTOBIN,
            send::PROTOCOL_DIDADIT,
            send::PROTOCOL_7PLUS,
            send::PROTOCOL_GOTEXT,
            send::PROTOCOL_YAPP,
        ];
        if text {
            ui::set_checked(root, send::PROTOCOL_TEXT, true);
            for p in others {
                ui::set_checked(root, p, false);
            }
            self.protocol_click(root);
        }
        for p in others {
            ui::set_enabled(root, p, !text);
        }
        self.done = if text {
            !ui::text(root, send::TEXT).is_empty()
        } else {
            !ui::list_items(root, send::FILES).is_empty()
        };
    }

    /// The entries follow the list box, keeping what was set for a file. An item is the path
    /// of its entry as text; each entry belongs to one item.
    fn update_files(&mut self, root: &Control) {
        let mut old = std::mem::take(&mut self.files);
        for name in ui::list_items(root, send::FILES) {
            match old.iter().position(|e| e.path.to_string_lossy() == name.as_str()) {
                Some(i) => self.files.push(old.remove(i)),
                None => self.files.push(FileEntry::new(PathBuf::from(&name))),
            }
        }
        let files = &self.files;
        self.made.retain(|item, _| files.iter().any(|e| e.path.to_string_lossy() == item.as_str()));
        for e in &mut self.files {
            if let Some(m) = self.made.get(e.path.to_string_lossy().as_ref())
                && e.size != m.data.len() as u64
            {
                e.size = m.data.len() as u64;
                e.parts = None;
            }
        }
    }

    /// The bytes that go on the air: the parts chosen of each file.
    fn size(&self, root: &Control) -> u64 {
        let kb = Self::part_kb(root).filter(|_| self.binary() && ui::checked(root, send::SPLIT));
        let sent = |e: &FileEntry| match (&e.parts, kb) {
            (Some(parts), Some(kb)) => {
                let part = u64::from(kb) * 1024;
                let of = |i: usize| e.size.saturating_sub(i as u64 * part).min(part);
                parts.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| of(i)).sum()
            }
            _ => e.size,
        };
        self.files.iter().map(sent).sum()
    }

    /// The picture selected in the list, if it is the only file selected.
    fn selected_picture(root: &Control) -> Option<String> {
        let mut selected = Self::selected_files(root).into_iter();
        let (Some(i), None) = (selected.next(), selected.next()) else { return None };
        let item = ui::list_items(root, send::FILES).into_iter().nth(i)?;
        crate::picture::is_picture(Path::new(&item)).then_some(item)
    }

    fn selected_files(root: &Control) -> Vec<usize> {
        root.find(send::FILES)
            .and_then(|c| match &c.kind {
                Kind::ListBox(lb) => Some(lists::listbox_selected(lb, &lb.list)),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Adds files to the list, each once ([`sendfile::same_path`]); the entries keep the
    /// paths as they came.
    fn add_files(&mut self, root: &mut Control, paths: Vec<PathBuf>) {
        self.update_files(root);
        for p in paths {
            if !self.files.iter().any(|e| sendfile::same_path(&e.path, &p)) {
                self.files.push(FileEntry::new(p));
            }
        }
        let items: Vec<String> =
            self.files.iter().map(|e| e.path.to_string_lossy().into_owned()).collect();
        ui::set_list_items(root, send::FILES, &items);
        // (in the order of the list)
        self.update_files(root);
        self.done = !items.is_empty();
    }

    /// The part size typed, if valid.
    fn part_kb(root: &Control) -> Option<u32> {
        ui::text(root, send::PART_SIZE)
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|n| (sendfile::MIN_PART_KB..=sendfile::MAX_PART_KB).contains(n))
    }

    /// The part size field left: a size that is no number or too small becomes the smallest,
    /// one too large the largest.
    fn part_size_exit(root: &mut Control) {
        let n = ui::text(root, send::PART_SIZE).trim().parse::<i64>().unwrap_or(-1);
        if n < sendfile::MIN_PART_KB as i64 {
            ui::set_text(root, send::PART_SIZE, &sendfile::MIN_PART_KB.to_string());
        } else if n > sendfile::MAX_PART_KB as i64 {
            ui::set_text(root, send::PART_SIZE, &sendfile::MAX_PART_KB.to_string());
        }
    }

    /// The part size changed: the number of parts per file; a selection of parts made for
    /// another number is dropped.
    fn parts_changed(&mut self, root: &mut Control) {
        let kb = Self::part_kb(root);
        let rows: Vec<Row> = self
            .files
            .iter_mut()
            .map(|e| {
                let count = match kb {
                    Some(kb) => {
                        let n = sendfile::part_count(e.size, kb);
                        if e.parts.as_ref().is_some_and(|p| p.len() as u64 != n) {
                            e.parts = None;
                        }
                        n.to_string()
                    }
                    None => "-".into(),
                };
                let remark = e.parts.as_deref().map(sendfile::parts_text).unwrap_or_default();
                Row::new([
                    e.name(),
                    format!("{} kB", e.size.saturating_sub(1) / 1024 + 1),
                    count,
                    remark,
                ])
            })
            .collect();
        if let Some(lv) = root.find_list_mut(send::PARTS) {
            let sel = lists::selected_row(lv);
            lv.rows = rows;
            lists::select_row(lv, sel);
        }
    }

    /// The controls of the parts on or off.
    fn enable_parts(root: &mut Control, on: bool) {
        for n in [
            send::PART_SIZE_LABEL,
            send::PART_SIZE_UNIT,
            send::PART_SIZE,
            send::PART_SIZE_UPDOWN,
            send::PARTS,
        ] {
            ui::set_enabled(root, n, on);
        }
        // off: nothing selected
        if !on && let Some(lv) = root.find_list_mut(send::PARTS) {
            lists::select_row(lv, None);
        }
        state_color(root, send::PARTS, on);
        state_color(root, send::PART_SIZE, on);
        let selected =
            root.find_list(send::PARTS).is_some_and(|lv| lists::selected_row(lv).is_some());
        ui::set_enabled(root, send::PARTS_PROPERTIES, on && selected);
    }

    fn binary(&self) -> bool {
        matches!(self.protocol, SendProtocol::AutoBin | SendProtocol::Didadit)
    }

    /// The page with parts and mailbox texts is entered: as the mailbox text boxes were
    /// clicked, their memos get the focus if they are on.
    fn enter_options(&mut self, cx: &mut Context) {
        let root = cx.root();
        let b = self.binary();
        ui::set_enabled(root, send::SPLIT, b);
        if !b {
            ui::set_checked(root, send::SPLIT, false);
        }
        Self::enable_parts(root, b && ui::checked(root, send::SPLIT));
        self.parts_changed(root);
        mailbox_text(cx, false);
        mailbox_text(cx, true);
    }

    /// Weiter and Zurück: the first control of the page gets the focus.
    fn go(&mut self, cx: &mut Context, forward: bool) {
        let root = cx.root();
        let cur = Self::active_page(root);
        if PAGES[cur] == send::FILES_PAGE {
            self.update_files(root);
        }
        let next = if forward {
            (cur + 1..PAGES.len()).find(|&i| Self::page_enabled(root, PAGES[i]))
        } else {
            (0..cur).rev().find(|&i| Self::page_enabled(root, PAGES[i]))
        };
        let Some(i) = next else { return };
        Self::set_page(root, i);
        let more = (i + 1..PAGES.len()).any(|k| Self::page_enabled(root, PAGES[k]));
        ui::set_enabled(root, send::NEXT, more);
        ui::set_enabled(root, send::BACK, i >= 1);
        if let Some(first) = crate::dialogs::first_tab_stop(root, PAGES[i]) {
            focus(cx, &first);
        }
        // (Delphi did this only for Weiter)
        if forward && PAGES[i] == send::OPTIONS_PAGE {
            self.enter_options(cx);
        }
    }

    /// The options of the send.
    fn options(&self, root: &Control) -> Options {
        let mut o = Options::new(self.protocol);
        if ui::checked(root, send::SEND_TEXT_BEFORE) {
            o.text_before = Some(ui::text(root, send::TEXT_BEFORE));
        }
        if ui::checked(root, send::SEND_TEXT_AFTER) {
            o.text_after = Some(ui::text(root, send::TEXT_AFTER));
        }
        if self.binary() && ui::checked(root, send::SPLIT) {
            o.part_kb = Self::part_kb(root);
        }
        if self.pgp_keys.is_some()
            && ui::enabled(root, send::PGP_SIGN)
            && ui::checked(root, send::PGP_SIGN)
        {
            let i = root.find(send::PGP_KEY).and_then(Control::selected);
            let key = i
                .and_then(|i| self.pgp_keys.as_ref().and_then(|k| k.get(i).cloned()))
                .unwrap_or_default();
            o.pgp = Some(PgpSign { key, comment: ui::text(root, send::PGP_COMMENT) });
        }
        o
    }
}

/// Adds a file, or the files in a folder and its subfolders (not those starting with a
/// dot), each once. Links to folders inside the dropped folder are not followed (a link to a
/// parent would recurse without end).
fn add_dropped(items: &mut Vec<PathBuf>, path: &Path) {
    if portable::fs::is_dir(path) {
        let Ok(rd) = portable::fs::read_dir(path) else { return };
        let mut entries: Vec<PathBuf> = rd
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_type().is_ok_and(|t| !t.is_symlink()) || !portable::fs::is_dir(e.path())
            })
            .map(|e| e.path())
            .collect();
        entries.sort();
        for e in entries {
            let hidden = e.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if e.is_dir() && hidden {
                continue;
            }
            add_dropped(items, &e);
        }
    } else if portable::fs::is_there(path) && !items.iter().any(|i| sendfile::same_path(i, path)) {
        items.push(path.to_path_buf());
    }
}

/// Word wrap switched: the text wraps in the field, with only the vertical bar then.
fn text_wrap(root: &mut Control) {
    let wrap = ui::checked(root, send::TEXT_WORD_WRAP);
    ui::set_word_wrap(root, send::TEXT, wrap);
    if let Some(Kind::Edit(e)) = root.find_mut(send::TEXT).map(|c| &mut c.kind) {
        e.scroll_bars = if wrap { ScrollBars::Vertical } else { ScrollBars::Both };
    }
}

/// A mailbox text box switched (or the page entered): its memo and templates on or off; the
/// memo gets the focus if it can.
fn mailbox_text(cx: &mut Context, after: bool) {
    let (check, memo, button) = if after {
        (send::SEND_TEXT_AFTER, send::TEXT_AFTER, send::TEMPLATES_AFTER)
    } else {
        (send::SEND_TEXT_BEFORE, send::TEXT_BEFORE, send::TEMPLATES_BEFORE)
    };
    let root = cx.root();
    let on = ui::checked(root, check);
    ui::set_enabled(root, memo, on);
    state_color(root, memo, on);
    ui::set_enabled(root, button, on);
    focus(cx, memo);
}

impl App {
    /// Opens the send wizard: one per channel.
    pub(super) fn open_send(&mut self, forms: &Forms, cx: &mut Context, no: usize) {
        if no == 0 {
            return;
        }
        // the channel's dialog is open already: it comes to the front
        if let Some(id) = self.send_dialog_of(no) {
            cx.bring_to_front(id);
            return;
        }
        let mut f = match forms.load(send::FORM, cx.fonts()) {
            Ok(f) => f,
            Err(e) => {
                crate::log::error(format_args!("send_file: {e}"));
                return;
            }
        };
        let mut d = SendDialog {
            channel: no,
            ask_close: true,
            files: Vec::new(),
            made: HashMap::new(),
            protocol: SendProtocol::AutoBin,
            done: false,
            pgp_keys: None,
            pgp_asked: None,
            sending: None,
        };
        SendDialog::set_page(&mut f, 0);
        // (a page gets no pictures from the clipboard)
        if cfg!(target_family = "wasm") {
            crate::controls::set_visible(&mut f, send::PASTE_PICTURE, false);
        }
        ui::set_enabled(&mut f, send::BACK, false);
        ui::set_text(&mut f, send::TEXT_BEFORE, &self.config.run.history.send_text_before);
        ui::set_text(&mut f, send::TEXT_AFTER, &self.config.run.history.send_text_after);
        ui::set_text(&mut f, send::PGP_COMMENT, &self.config.extended.pgp.comment);
        // gpg is asked for its version and keys by another thread (two starts of gpg): the
        // wizard opens at once and gets them when they have come (`send_pgp_answered`);
        // until then it is as without gpg
        ui::set_caption(&mut f, send::PGP_INFO, "");
        let (tx, rx) = mpsc::channel();
        let (ask, wake) = (self.ui.ask_gpg, self.wake.clone());
        let asked = portable::work("gpg keys", move || {
            let _ = tx.send(ask());
            wake();
        });
        match asked {
            Ok(_) => d.pgp_asked = Some(rx),
            Err(_) => ui::set_caption(&mut f, send::PGP_INFO, tr!(S::NEED_PGP)),
        }
        ui::set_checked(&mut f, send::SEND_FILES, true);
        crate::controls::set_visible(&mut f, send::PROTOCOL_YAPP, self.core.sends_yapp());
        ui::set_checked(&mut f, send::ZIP, self.config.run.history.sending.zip);
        text_wrap(&mut f);
        // the binary mode of the connection, AutoBin without one
        let mode = if self.has_connection(no) {
            self.model.info(no).and_then(|i| i.bin_mode)
        } else {
            None
        };
        let button = match mode {
            Some(paxcore::BinaryProtocol::Text) => send::PROTOCOL_TEXT,
            Some(paxcore::BinaryProtocol::Didadit) => send::PROTOCOL_DIDADIT,
            Some(paxcore::BinaryProtocol::AutoBin) | None => send::PROTOCOL_AUTOBIN,
        };
        for r in [
            send::PROTOCOL_TEXT,
            send::PROTOCOL_AUTOBIN,
            send::PROTOCOL_DIDADIT,
            send::PROTOCOL_7PLUS,
            send::PROTOCOL_GOTEXT,
            send::PROTOCOL_YAPP,
        ] {
            ui::set_checked(&mut f, r, r == button);
        }
        d.protocol_click(&mut f);
        d.send_kind(&mut f, false);
        self.dialogs.show(cx, f, d);
        self.update_send_dialogs(cx, no);
    }

    /// The send wizard of channel `no`, if it is open.
    pub(super) fn send_dialog_of(&self, no: usize) -> Option<FormId> {
        self.dialogs.all::<SendDialog>().find(|(_, d)| d.channel == no).map(|(id, _)| id)
    }

    /// The channels with a send wizard open.
    pub(super) fn send_channels(&self) -> std::collections::BTreeSet<usize> {
        self.dialogs.all::<SendDialog>().map(|(_, d)| d.channel).collect()
    }

    /// gpg has answered a send wizard (`AppEvent::Wake`): its PGP page shows the keys.
    pub(super) fn send_pgp_answered(&mut self, cx: &mut Context) {
        for (id, d) in self.dialogs.all_mut::<SendDialog>() {
            let answer = match d.pgp_asked.as_ref().map(mpsc::Receiver::try_recv) {
                None | Some(Err(mpsc::TryRecvError::Empty)) => continue,
                Some(Ok(pgp)) => pgp,
                // the thread ended without an answer: as without gpg
                Some(Err(mpsc::TryRecvError::Disconnected)) => PgpKeys { info: None, keys: None },
            };
            d.pgp_asked = None;
            if let Some(root) = cx.get(id) {
                d.show_pgp(root, answer, &self.config.extended.pgp.key);
            }
        }
    }

    /// Files dropped on the channel. A new wizard sends only them; an open one gets them added.
    pub(super) fn send_dropped(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        no: usize,
        files: &[PathBuf],
    ) {
        let (id, new) = match self.send_dialog_of(no) {
            Some(id) => (id, false),
            None => {
                self.open_send(forms, cx, no);
                match self.send_dialog_of(no) {
                    Some(id) => (id, true),
                    None => return,
                }
            }
        };
        let (Some(d), Some(root)) = (self.dialogs.get_mut::<SendDialog>(id), cx.get(id)) else {
            return;
        };
        if new {
            for n in [send::SEND_FILES, send::SEND_TEXT, send::FILES_PAGE, send::TEXT_PAGE] {
                ui::set_enabled(root, n, false);
            }
            ui::set_list_items(root, send::FILES, &[]);
        }
        // files are sent as files
        if !ui::checked(root, send::SEND_FILES) {
            ui::set_checked(root, send::SEND_FILES, true);
            ui::set_checked(root, send::SEND_TEXT, false);
            d.send_kind(root, false);
        }
        let mut dropped = Vec::new();
        for f in files {
            add_dropped(&mut dropped, f);
        }
        d.add_files(root, dropped);
        self.update_send_dialogs(cx, no);
    }

    /// Text dropped on the channel. A new wizard sends it as text, on the text page; an open
    /// one gets it appended on a line of its own and comes to the front.
    pub(super) fn send_dropped_text(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        no: usize,
        text: &str,
    ) {
        let (id, new) = match self.send_dialog_of(no) {
            Some(id) => (id, false),
            None => {
                self.open_send(forms, cx, no);
                match self.send_dialog_of(no) {
                    Some(id) => (id, true),
                    None => return,
                }
            }
        };
        let (Some(d), Some(root)) = (self.dialogs.get_mut::<SendDialog>(id), cx.get(id)) else {
            return;
        };
        if !ui::checked(root, send::SEND_TEXT) {
            ui::set_checked(root, send::SEND_FILES, false);
            ui::set_checked(root, send::SEND_TEXT, true);
            d.send_kind(root, true);
        }
        let mut s = if new { String::new() } else { ui::text(root, send::TEXT) };
        if new {
            ui::set_enabled(root, send::SEND_FILES, false);
            ui::set_enabled(root, send::SEND_TEXT, false);
        } else if !s.is_empty() && !s.ends_with(['\r', '\n']) {
            s.push('\n');
        }
        s.push_str(text);
        ui::set_text(root, send::TEXT, &s);
        d.done = !s.is_empty();
        SendDialog::set_page(root, 2);
        ui::set_enabled(root, send::BACK, true);
        ui::set_enabled(root, send::NEXT, true);
        self.update_send_dialogs(cx, no);
        if !new {
            cx.bring_to_front(id);
        }
    }

    /// Files or text dropped on a send wizard itself: added as on its channel, also without a
    /// connection; the page with the files shows them.
    pub(super) fn dropped_on_wizard(&mut self, forms: &Forms, cx: &mut Context, what: Dropped) {
        let id = cx.form();
        let Some(no) = self.dialogs.get_mut::<SendDialog>(id).map(|d| d.channel) else { return };
        match what {
            Dropped::Text(text) => self.send_dropped_text(forms, cx, no, text),
            Dropped::Files(files) => {
                self.send_dropped(forms, cx, no, files);
                let root = cx.root();
                if SendDialog::page_enabled(root, send::FILES_PAGE) {
                    SendDialog::set_page(root, 1);
                    ui::set_enabled(root, send::BACK, true);
                    ui::set_enabled(root, send::NEXT, true);
                }
            }
        }
    }

    /// The wizards of a channel after a change of its connection or queue: caption, queue,
    /// Fertigstellen.
    pub(super) fn update_send_dialogs(&self, cx: &mut Context, channel: usize) {
        for (id, d) in self.dialogs.all::<SendDialog>().filter(|(_, d)| d.channel == channel) {
            self.update_send_dialog(cx, id, d);
        }
    }

    /// All open send wizards (`update_send_dialogs`).
    pub(super) fn update_all_send_dialogs(&self, cx: &mut Context) {
        for c in self.send_channels() {
            self.update_send_dialogs(cx, c);
        }
    }

    /// The bits per second a transfer on `channel` gets: as measured in the last one of this
    /// connection (true), else half of what its radio channel sends (acknowledgements, keying
    /// and waiting take the rest); None: not known.
    fn send_rate(&self, channel: usize) -> Option<(u32, bool)> {
        let info = self.model.info(channel)?;
        if info.status == paxcore::ConnStatus::Disconnected {
            return None;
        }
        if let Some(c) = self.model.channel_ui(channel).filter(|c| c.rate > 0) {
            return Some((c.rate, true));
        }
        let device = self.config.devices.get(self.model.ports.device_index(info.port)?)?;
        let radio = match &device.kind {
            config::DeviceKind::Soundmodem(s) => s.baudrate,
            // (the two satellite modes: the slower direction)
            config::DeviceKind::Aatis(t) if t.baudrate > 9600 || t.baudrate == 1296 => 1200,
            config::DeviceKind::Aatis(t) => t.baudrate,
            _ => return None,
        };
        Some((radio / 2, false))
    }

    /// `size` bytes, and how long the `air` bytes they make take on `channel` if that is known
    /// ("45 kB, etwa 10 min (gemessen: 610 Bit/s)"); `at_most`: they may get fewer.
    fn size_text(&self, channel: usize, size: u64, air: u64, at_most: bool) -> String {
        let size = format!("{} kB", size.div_ceil(1024));
        let Some((rate, measured)) = self.send_rate(channel).filter(|(r, _)| *r > 0) else {
            return size;
        };
        let minutes = air.saturating_mul(8) / u64::from(rate).saturating_mul(60).max(1);
        let time = match (minutes / 60, minutes % 60) {
            (0, 0) => tr!(S::TIME_UNDER).to_string(),
            (h, m) => {
                let time = if h == 0 { format!("{m} min") } else { format!("{h} h {m} min") };
                if at_most { tr!(S::TIME_AT_MOST, time) } else { tr!(S::TIME_ABOUT, time) }
            }
        };
        if measured {
            tr!(S::SIZE_MEASURED, size, time, rate)
        } else {
            tr!(S::SIZE_ESTIMATED, size, time)
        }
    }

    /// The send wizard `id` (`update_send_dialogs`).
    fn update_send_dialog(&self, cx: &mut Context, id: FormId, d: &SendDialog) {
        let channel = d.channel;
        let call = self
            .model
            .info(channel)
            .filter(|i| i.status != paxcore::ConnStatus::Disconnected)
            .map(|i| i.call.clone());
        let connected =
            self.model.info(channel).is_some_and(|i| i.status == paxcore::ConnStatus::Connected);
        let names = self.queue_names(channel);
        let waiting = self.queue_waiting(channel);
        let Some(root) = cx.get(id) else { return };
        let zip = sendfile::takes_binary(d.protocol);
        ui::set_enabled(root, send::ZIP, zip);
        let size = d.size(root);
        // 7Plus: 62 bytes in a line of 70 characters
        let air = if d.protocol == SendProtocol::SevenPlus { size * 70 / 62 } else { size };
        let text = match d.files.len() {
            0 => String::new(),
            _ => self.size_text(channel, size, air, zip && ui::checked(root, send::ZIP)),
        };
        ui::set_caption(root, send::SIZE, &text);
        ui::set_enabled(root, send::SHRINK_PICTURE, SendDialog::selected_picture(root).is_some());
        root.set_caption(&tr!(S::SEND_TITLE, call.as_deref().unwrap_or(tr!(S::NOT_CONNECTED))));
        let page = if call.is_none() {
            2
        } else if names.is_empty() {
            1
        } else {
            0
        };
        if let Some(Kind::Stack(nb)) = root.find_mut(send::QUEUE_PAGES).map(|c| &mut c.kind) {
            nb.page_index = page;
        }
        ui::set_list_items(root, send::QUEUE, &names);
        // "Alle löschen": while a file waits behind the one being sent
        ui::set_enabled(root, send::QUEUE_DELETE, call.is_some() && waiting >= 1);
        let b = d.done && connected;
        ui::set_enabled(root, send::DONE, b);
        ui::set_default(root, send::DONE, b);
        ui::set_default(root, send::NEXT, !b);
    }

    fn send_dialog(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        d: &mut SendDialog,
        event: &Event,
    ) -> Flow {
        let id = cx.form();
        match event {
            // closing (also by [X] and Alt+F4) asks before the typed text is dropped
            Event::Close(_) => {
                if d.ask_close
                    && ui::checked(cx.root(), send::SEND_TEXT)
                    && !ui::text(cx.root(), send::TEXT).is_empty()
                {
                    self.ask(
                        forms,
                        cx,
                        "Paxon",
                        tr!(S::REALLY_CANCEL_TEXT_INPUT),
                        &[Button::Yes, Button::No],
                        move |app: &mut App, _: &Forms, cx: &mut Context, r| {
                            if r != DialogResult::Yes {
                                return;
                            }
                            if let Some(d) = app.dialogs.get_mut::<SendDialog>(id) {
                                d.ask_close = false;
                            }
                            cx.close(id, DialogResult::Cancel);
                        },
                    );
                    return Flow::StayOpen;
                }
            }
            // the templates open when the button goes down (the menu then takes the release)
            Event::MouseDown(n, ..)
                if (n == send::TEMPLATES_BEFORE || n == send::TEMPLATES_AFTER)
                    && ui::enabled(cx.root(), n) =>
            {
                self.templates_popup(cx, n == send::TEMPLATES_AFTER)
            }
            Event::Click(n) => match n.as_str() {
                send::NEXT => d.go(cx, true),
                send::BACK => d.go(cx, false),
                send::PROTOCOL_TEXT
                | send::PROTOCOL_AUTOBIN
                | send::PROTOCOL_DIDADIT
                | send::PROTOCOL_7PLUS
                | send::PROTOCOL_GOTEXT
                | send::PROTOCOL_YAPP => d.protocol_click(cx.root()),
                send::QUEUE_DELETE => self.remove_waiting_files(d.channel),
                send::SEND_FILES => d.send_kind(cx.root(), false),
                send::SEND_TEXT => d.send_kind(cx.root(), true),
                send::ADD_FILE => {
                    let dir = self.folders().reception;
                    let picked = self.ui.host.pick_files(tr!(S::OPEN_DIALOG_TITLE), &dir);
                    d.add_files(cx.root(), picked);
                }
                send::REMOVE_FILE => {
                    let root = cx.root();
                    let mut items = ui::list_items(root, send::FILES);
                    let selected = SendDialog::selected_files(root);
                    for i in selected.into_iter().rev() {
                        if i < items.len() {
                            items.remove(i);
                        }
                    }
                    ui::set_list_items(root, send::FILES, &items);
                    d.update_files(root);
                    d.done = !items.is_empty();
                }
                send::SHRINK_PICTURE => {
                    if let Some(item) = SendDialog::selected_picture(cx.root()) {
                        let pasted = d.made.get(&item).and_then(|m| m.pasted.clone());
                        self.open_picture(forms, cx, id, item, pasted);
                    }
                }
                send::PASTE_PICTURE => {
                    let picture = self.ui.host.clipboard_image();
                    let picture = picture.and_then(|(w, h, p)| crate::picture::from_rgba(w, h, p));
                    let Some(picture) = picture else {
                        let text = tr!(S::NO_PICTURE);
                        self.ask(forms, cx, "Paxon", text, &[Button::Ok], no_answer);
                        return Flow::Continue;
                    };
                    let at = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H-%M-%S");
                    let item = format!("{} {at}.jpg", tr!(S::PICTURE_NAME));
                    self.open_picture(forms, cx, id, item, Some(Arc::new(picture)));
                }
                send::ZIP => {
                    self.config.run.history.sending.zip = ui::checked(cx.root(), send::ZIP)
                }
                send::TEXT_WORD_WRAP => text_wrap(cx.root()),
                send::SPLIT => {
                    let on = d.binary() && ui::checked(cx.root(), send::SPLIT);
                    SendDialog::enable_parts(cx.root(), on);
                }
                send::SEND_TEXT_BEFORE => mailbox_text(cx, false),
                send::SEND_TEXT_AFTER => mailbox_text(cx, true),
                send::PGP_SIGN => {
                    d.pgp_enabled(cx.root(), d.protocol == SendProtocol::Text);
                    // checked: the key list gets the focus
                    if ui::checked(cx.root(), send::PGP_SIGN) {
                        focus(cx, send::PGP_KEY);
                    }
                }
                send::TEMPLATES_BEFORE | send::TEMPLATES_AFTER => {
                    self.templates_popup(cx, n == send::TEMPLATES_AFTER)
                }
                send::PARTS_PROPERTIES => self.open_parts(forms, cx, d),
                // its dialog result brings the Event::Close that asks before closing
                send::CANCEL => {}
                send::DONE => return self.send_done(forms, cx, d),
                t if t.starts_with(send::TEMPLATE_BEFORE_PREFIX)
                    || t.starts_with(send::TEMPLATE_AFTER_PREFIX) =>
                {
                    let after = t.starts_with(send::TEMPLATE_AFTER_PREFIX);
                    let prefix = if after {
                        send::TEMPLATE_AFTER_PREFIX
                    } else {
                        send::TEMPLATE_BEFORE_PREFIX
                    };
                    let rest = &t[prefix.len()..];
                    if rest == send::TEMPLATE_EDIT {
                        self.open_templates(forms, cx, after);
                    } else if let Ok(i) = rest.parse::<usize>() {
                        let list = self.templates(after);
                        if let Some(text) = list.get(i) {
                            let memo = if after { send::TEXT_AFTER } else { send::TEXT_BEFORE };
                            ui::set_text(cx.root(), memo, text);
                        }
                    }
                }
                _ => {}
            },
            Event::Change(n) => match n.as_str() {
                send::TEXT => d.done = !ui::text(cx.root(), send::TEXT).is_empty(),
                send::PART_SIZE => d.parts_changed(cx.root()),
                send::PARTS => {
                    let on = ui::enabled(cx.root(), send::PARTS);
                    SendDialog::enable_parts(cx.root(), on);
                }
                _ => {}
            },
            Event::Exit(n) if n == send::PART_SIZE => {
                SendDialog::part_size_exit(cx.root());
                d.parts_changed(cx.root());
            }
            Event::DoubleClick(n) if n == send::PARTS => self.open_parts(forms, cx, d),
            _ => {}
        }
        Flow::Continue
    }
}
