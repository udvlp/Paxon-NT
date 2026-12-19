//! The send wizard with its templates and the choice of parts. Fertigstellen queues the files
//! on the channel's connection (`App::send_file`); the core makes the jobs.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use paxcore::SendFile;
use paxon::sendfile::{self, FileEntry, Options, PgpSign, SendError, SendProtocol};
use widgets::input::Event;
use widgets::lists::{self, Row};
use widgets::widget::{self, DialogResult, Kind, ScrollBars};
use widgets::window::{AppEvent, Context, Flow, FormId};
use widgets::{Control, Face, Rect, color};

use i18n::{send_file as S, tr};

use super::App;
use super::actions::no_answer;
use super::dialogs::Dialog;
use super::ui::{self, Button};
use crate::Forms;
use paxon::forms::main::id as main_win;
use paxon::forms::send_file::id as send;
use paxon::forms::send_file_parts::id as parts;
use paxon::forms::send_file_templates::id as templates;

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
                let e = paxon::pgpcheck::error_text(&e);
                PgpKeys { info: Some(format!("{version}\r{e}")), keys: None }
            }
        }
    }
}

/// What is made for a send: a file's path (as the list shows it) and the file to send or the
/// error, or the typed text to send. Signing waits for gpg (and its passphrase window).
pub(super) enum Made {
    File(String, Result<SendFile, SendError>),
    Text(Result<SendFile, SendError>),
}

/// The files of a Fertigstellen, one after the other: a message about one waits for its
/// answer before the next follows (Delphi's messages were modal).
pub(super) struct Sending {
    files: VecDeque<FileEntry>,
    opts: Options,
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

/// The templates dialog of a send wizard.
struct TemplatesDialog {
    /// The templates of the text after (else before).
    after: bool,
    items: Vec<String>,
    selected: Option<usize>,
}

/// The part selection of a file of a send wizard.
pub(super) struct PartsDialog {
    /// The send wizard.
    pub(super) owner: FormId,
    /// The file, in the wizard's list.
    pub(super) file: usize,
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

impl Dialog for TemplatesDialog {
    fn event(&mut self, _: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let t = self;
        let fonts = cx.fonts();
        let root = cx.root();
        match event {
            Event::Change(n) if n == templates::TEMPLATES => {
                let sel =
                    root.find(templates::TEMPLATES).and_then(|lv| lists::selected_row(&lv.list));
                t.selected = sel;
                let text = sel.and_then(|i| t.items.get(i)).cloned().unwrap_or_default();
                ui::set_text(root, templates::TEXT, &text);
                ui::set_enabled(root, templates::TEXT, sel.is_some());
            }
            Event::Change(n) if n == templates::TEXT => {
                if let Some(i) = t.selected
                    && let Some(item) = t.items.get_mut(i)
                {
                    // lines end in CR LF, as the templates are stored
                    *item = ui::text(root, templates::TEXT).replace('\n', "\r\n");
                    let short = short_text(item, template_width(root), fonts);
                    if let Some(row) =
                        root.find_mut(templates::TEMPLATES).and_then(|lv| lv.list.rows.get_mut(i))
                    {
                        row.cells = vec![short];
                    }
                }
            }
            Event::Click(n) if n == templates::ADD && t.items.len() < 100 => {
                t.items.push(String::new());
                let i = t.items.len() - 1;
                t.selected = Some(i);
                if let Some(lv) = root.find_mut(templates::TEMPLATES) {
                    lv.list.rows.push(Row::new([""]));
                    lists::select_row(&mut lv.list, Some(i));
                }
                ui::set_text(root, templates::TEXT, "");
                ui::set_enabled(root, templates::TEXT, true);
                let id = cx.form();
                cx.set_focus(id, templates::TEXT);
            }
            Event::Click(n) if n == templates::REMOVE => {
                // the entry that moves up into its place is selected (the last one if the last
                // was removed)
                if let Some(i) = t.selected.filter(|&i| i < t.items.len()) {
                    t.items.remove(i);
                    let next = (!t.items.is_empty()).then(|| i.min(t.items.len() - 1));
                    t.selected = next;
                    if let Some(lv) = root.find_mut(templates::TEMPLATES) {
                        lv.list.rows.remove(i);
                        lists::select_row(&mut lv.list, next);
                    }
                    let text = next.map_or("", |n| t.items[n].as_str());
                    ui::set_text(root, templates::TEXT, text);
                    ui::set_enabled(root, templates::TEXT, next.is_some());
                }
                // the list gets the focus
                focus(cx, templates::TEMPLATES);
            }
            _ => {}
        }
        Flow::Continue
    }

    /// OK: the templates are stored.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        result: DialogResult,
        _: &mut Control,
    ) {
        if result != DialogResult::Ok {
            return;
        }
        let list = if self.after {
            &mut app.config.templates.send_text_after
        } else {
            &mut app.config.templates.send_text_before
        };
        // empty templates are not kept
        list.items = self.items.into_iter().filter(|s| !s.is_empty()).collect();
        list.version = config::TEMPLATES_VERSION.to_string();
    }
}

impl Dialog for PartsDialog {
    /// The right button on a part's caption toggles the selected parts.
    fn event(&mut self, _: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        if let Event::RightMouseDown(n, x, y) = event
            && n == parts::PARTS
        {
            let fonts = cx.fonts();
            let root = cx.root();
            let Some(r) = abs_rect(root, parts::PARTS) else { return Flow::Continue };
            let on_label = root.find(parts::PARTS).and_then(|c| match &c.kind {
                Kind::ListView(lv) => lists::listview_label_at(
                    lv,
                    &c.ui,
                    &c.list,
                    r,
                    &c.face(fonts),
                    &fonts.assets(),
                    *x,
                    *y,
                ),
                _ => None,
            });
            if on_label.is_some() {
                toggle_parts(root);
            }
        }
        Flow::Continue
    }

    /// Space toggles the selected parts.
    fn key(
        &mut self,
        _: &mut App,
        _: &Forms,
        cx: &mut Context,
        key: widgets::input::Key,
        _: widgets::input::Mods,
    ) -> Option<Flow> {
        if key != widgets::input::Key::Space || cx.focused().as_deref() != Some(parts::PARTS) {
            return None;
        }
        toggle_parts(cx.root());
        Some(Flow::UsedUp)
    }

    /// With OK the file sends only the parts checked.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        let Some(d) = app.dialogs.get_mut::<SendDialog>(self.owner) else { return };
        if result == DialogResult::Ok
            && let Some(e) = d.files.get_mut(self.file)
            && let Some(lv) = root.find(parts::PARTS)
        {
            let parts: Vec<bool> = lv.list.rows.iter().map(|r| r.state & 1 == 1).collect();
            e.parts = if parts.iter().all(|&p| p) { None } else { Some(parts) };
        }
        if let Some(r) = cx.get(self.owner) {
            d.parts_changed(r);
        }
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

/// A template as a menu item: its short text (`short_text`) at most 320 pixels wide in the
/// menu font; "&" shows as itself.
fn menu_caption(t: &str, fonts: &widgets::Fonts) -> String {
    short_text_in(t, 320, &widgets::menu::menu_face(fonts)).replace('&', "&&")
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
        if let Some(lv) = root.find_mut(send::PARTS) {
            let sel = lists::selected_row(&lv.list);
            lv.list.rows = rows;
            lists::select_row(&mut lv.list, sel);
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
        if !on && let Some(lv) = root.find_mut(send::PARTS) {
            lists::select_row(&mut lv.list, None);
        }
        state_color(root, send::PARTS, on);
        state_color(root, send::PART_SIZE, on);
        let selected =
            root.find(send::PARTS).is_some_and(|lv| lists::selected_row(&lv.list).is_some());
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
        if let Some(first) = paxon::dialogs::first_tab_stop(root, PAGES[i]) {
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
    if path.is_dir() {
        let Ok(rd) = std::fs::read_dir(path) else { return };
        let mut entries: Vec<PathBuf> = rd
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink()) || !e.path().is_dir())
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
    } else if path.exists() && !items.iter().any(|i| sendfile::same_path(i, path)) {
        items.push(path.to_path_buf());
    }
}

/// The width a template's short text may take: the list's column less 8.
fn template_width(root: &Control) -> i32 {
    root.find(templates::TEMPLATES).map_or(100, |lv| lv.rect.w - 4 - 2 - 8)
}

/// The built-in templates of the text before or after a file, in the current language.
/// The settings get them when the templates are first used
/// (`config::TemplateList::merge_defaults`).
fn built_in_templates(after: bool) -> Vec<String> {
    use i18n::send_file as S;
    let ids: &[i18n::Id] = if after {
        &[
            S::STANDARD_TEXT_AFTER_TEMPLATE0,
            S::STANDARD_TEXT_AFTER_TEMPLATE1,
            S::STANDARD_TEXT_AFTER_TEMPLATE2,
            S::STANDARD_TEXT_AFTER_TEMPLATE3,
        ]
    } else {
        &[S::STANDARD_TEXT_BEFORE_TEMPLATE0, S::STANDARD_TEXT_BEFORE_TEMPLATE1]
    };
    ids.iter().map(|&id| i18n::tr!(id).to_string()).collect()
}

/// The short text of a template: letters and digits as they are, a single space for
/// line breaks and spaces, at most three other characters in a row; too wide, cut in the
/// middle with "...".
fn short_text(s: &str, width: i32, fonts: &widgets::Fonts) -> String {
    short_text_in(s, width, &fonts.dialog(false))
}

/// `short_text` in the font `face` (`TSendFileTemplates.GetShortString`).
fn short_text_in(s: &str, width: i32, face: &Face) -> String {
    let mut out: Vec<char> = Vec::new();
    let (mut others, mut space) = (0, false);
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            others = 0;
            space = false;
            continue;
        }
        let c = if c == '\r' || c == '\n' {
            others = 0;
            ' '
        } else {
            c
        };
        if !space && c == ' ' {
            if !out.is_empty() {
                space = true;
                out.push(' ');
            }
        } else if c > ' ' && others < 3 {
            out.push(c);
            others += 1;
            space = false;
        }
    }
    // Too wide: characters go from the middle, one at a time, until the rest fits beside the
    // dots. The character before the middle goes each time, so those gone are one range
    // `gone` of `out`, growing by one at its start or its end; nothing is moved until the end.
    let width_of = |gone: &std::ops::Range<usize>| {
        let rest: String = out[..gone.start].iter().chain(&out[gone.end..]).collect();
        face.text_width(&rest)
    };
    let mut dots = 0;
    let mut gone = 0..0;
    loop {
        let len = out.len() - gone.len();
        if len == 0 {
            break;
        }
        let limit = width - dots;
        // Far more characters than pixels cannot fit (of four characters in a row at most
        // three are not letters or digits, and those have a width): not measured, so that a
        // long text costs one pass and not a measurement of the whole text per character.
        let far_too_long = limit < 0 || len > 2 * limit as usize + 8;
        if !far_too_long && width_of(&gone) <= limit {
            break;
        }
        let at = (len / 2).saturating_sub(1);
        if gone.is_empty() {
            gone = at..at + 1;
            dots = face.text_width("...");
        } else if at < gone.start {
            gone.start -= 1;
        } else {
            gone.end += 1;
        }
    }
    if gone.is_empty() {
        return out.into_iter().collect();
    }
    let len = out.len() - gone.len();
    let rest: Vec<char> = out[..gone.start].iter().chain(&out[gone.end..]).copied().collect();
    let at = (len / 2).saturating_sub(1);
    rest[..at].iter().chain(&['.'; 3]).chain(&rest[at..]).collect()
}

/// `short_text_in` as it was written first: the middle character removed and the whole text
/// measured again for each character too many. The reference of the tests.
#[cfg(test)]
fn short_text_slow(s: &str, width: i32, face: &Face) -> String {
    let mut out: Vec<char> = Vec::new();
    let (mut others, mut space) = (0, false);
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            others = 0;
            space = false;
            continue;
        }
        let c = if c == '\r' || c == '\n' {
            others = 0;
            ' '
        } else {
            c
        };
        if !space && c == ' ' {
            if !out.is_empty() {
                space = true;
                out.push(' ');
            }
        } else if c > ' ' && others < 3 {
            out.push(c);
            others += 1;
            space = false;
        }
    }
    let width_of = |v: &[char]| face.text_width(&v.iter().collect::<String>());
    let mut dots = 0;
    let mut cut = false;
    while !out.is_empty() && width_of(&out) > width - dots {
        out.remove((out.len() / 2).saturating_sub(1));
        if !cut {
            cut = true;
            dots = face.text_width("...");
        }
    }
    if cut {
        let at = out.len() / 2;
        out.splice(at.saturating_sub(1)..at.saturating_sub(1), "...".chars());
    }
    out.into_iter().collect()
}

/// The selected parts all checked if one of them is not, else all unchecked.
fn toggle_parts(root: &mut Control) {
    let Some(lv) = root.find_mut(parts::PARTS) else { return };
    let on = lv.list.rows.iter().any(|r| r.selected && r.state & 1 == 0);
    for r in lv.list.rows.iter_mut().filter(|r| r.selected) {
        r.state = on as u8;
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
                paxon::log::error(format_args!("send_file: {e}"));
                return;
            }
        };
        let mut d = SendDialog {
            channel: no,
            ask_close: true,
            files: Vec::new(),
            protocol: SendProtocol::AutoBin,
            done: false,
            pgp_keys: None,
            pgp_asked: None,
            sending: None,
        };
        SendDialog::set_page(&mut f, 0);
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
        let asked = std::thread::Builder::new().name("gpg keys".into()).spawn(move || {
            let _ = tx.send(ask());
            wake();
        });
        match asked {
            Ok(_) => d.pgp_asked = Some(rx),
            Err(_) => ui::set_caption(&mut f, send::PGP_INFO, tr!(S::NEED_PGP)),
        }
        ui::set_checked(&mut f, send::SEND_FILES, true);
        text_wrap(&mut f);
        // the binary mode of the connection, AutoBin without one
        let mode = if self.has_connection(no) {
            self.model.info(no).map_or(paxcore::BinMode::Unknown, |i| i.bin_mode)
        } else {
            paxcore::BinMode::Unknown
        };
        let button = match mode {
            paxcore::BinMode::Text => send::PROTOCOL_TEXT,
            paxcore::BinMode::Didadit => send::PROTOCOL_DIDADIT,
            _ => send::PROTOCOL_AUTOBIN,
        };
        for r in [
            send::PROTOCOL_TEXT,
            send::PROTOCOL_AUTOBIN,
            send::PROTOCOL_DIDADIT,
            send::PROTOCOL_7PLUS,
            send::PROTOCOL_GOTEXT,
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
                | send::PROTOCOL_GOTEXT => d.protocol_click(cx.root()),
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
                    let selected = root
                        .find(send::FILES)
                        .and_then(|c| match &c.kind {
                            Kind::ListBox(lb) => Some(lists::listbox_selected(lb, &c.list)),
                            _ => None,
                        })
                        .unwrap_or_default();
                    for i in selected.into_iter().rev() {
                        if i < items.len() {
                            items.remove(i);
                        }
                    }
                    ui::set_list_items(root, send::FILES, &items);
                    d.done = !items.is_empty();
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

    /// Fertigstellen: the history and PGP settings kept, the files (or the text) queued; on
    /// an error the dialog stays open with what was not sent.
    fn send_done(&mut self, forms: &Forms, cx: &mut Context, d: &mut SendDialog) -> Flow {
        let id = cx.form();
        if d.sending.is_some() {
            return Flow::Continue;
        }
        let root = cx.root();
        let opts = d.options(root);
        if opts.pgp.as_ref().is_some_and(|p| p.key.is_empty()) {
            self.ask(
                forms,
                cx,
                tr!(S::NO_PGP_KEY_TITLE),
                tr!(S::NO_PGP_KEY),
                &[Button::Ok],
                no_answer,
            );
            // the key list has the focus when the message is closed
            focus(cx, send::PGP_KEY);
            return Flow::Continue;
        }
        self.config.run.history.send_text_before = ui::text(root, send::TEXT_BEFORE);
        self.config.run.history.send_text_after = ui::text(root, send::TEXT_AFTER);
        self.config.extended.pgp.comment = ui::text(root, send::PGP_COMMENT);
        if let Some(p) = &opts.pgp {
            self.config.extended.pgp.key = p.key.clone();
        }
        if ui::checked(root, send::SEND_FILES) {
            d.update_files(root);
            d.sending = Some(Sending {
                files: d.files.iter().cloned().collect(),
                opts,
                sent: Vec::new(),
                failed: false,
                retry: None,
            });
            return self.send_files(forms, cx, id, d);
        }
        let text = ui::text(root, send::TEXT);
        let wrap = ui::checked(root, send::TEXT_WORD_WRAP);
        if opts.pgp.is_none() {
            let made = Made::Text(sendfile::text_to_send(&text, wrap, &opts));
            return self.send_made(forms, cx, id, d, made);
        }
        // gpg and its passphrase window are waited for by another thread
        self.start_signing(cx, id, move || Made::Text(sendfile::text_to_send(&text, wrap, &opts)));
        Flow::Continue
    }

    /// Goes on with the files of a Fertigstellen until a message waits for its answer, a file
    /// is being signed, or all are done: the dialog closes then, or stays open with the files
    /// not sent if one was refused or failed. Each file is checked (size, parts) and opened,
    /// a file that cannot be opened asked about until it opens or is left out.
    fn send_files(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        id: FormId,
        d: &mut SendDialog,
    ) -> Flow {
        let title = tr!(S::FILE_OPEN_ERROR_TITLE);
        loop {
            let Some(run) = d.sending.as_mut() else { return Flow::Continue };
            let (entry, checked) = match run.retry.take() {
                Some(e) => (e, true),
                None => match run.files.pop_front() {
                    Some(e) => (e, false),
                    None => return Self::send_files_end(cx, id, d),
                },
            };
            if !checked && let Err(e) = sendfile::check(&entry, &run.opts) {
                run.failed = true;
                let text = e.to_string();
                self.ask_on(forms, cx, id, title, &text, &[Button::Ok], Self::send_next(id));
                return Flow::Continue;
            }
            let file = match sendfile::open(&entry) {
                Ok(f) => f,
                Err(_) => {
                    run.retry = Some(entry);
                    let buttons = [Button::Yes, Button::No];
                    let text = tr!(S::FILE_OPEN_ERROR);
                    self.ask_on(
                        forms,
                        cx,
                        id,
                        title,
                        text,
                        &buttons,
                        move |app: &mut App, forms: &Forms, cx: &mut Context, r| {
                            app.send_resume(forms, cx, id, Some(r == DialogResult::Yes))
                        },
                    );
                    return Flow::Continue;
                }
            };
            let path = entry.path.to_string_lossy().to_string();
            let opts = run.opts.clone();
            if opts.pgp.is_some() {
                self.start_signing(cx, id, move || {
                    Made::File(path, sendfile::opened_file(&entry, file, &opts))
                });
                return Flow::Continue;
            }
            let made = sendfile::opened_file(&entry, file, &opts);
            if !self.file_made(forms, cx, id, d, path, made) {
                return Flow::Continue;
            }
        }
    }

    /// The file made for a file of the list is queued, an error is reported; a file counts as
    /// sent only when it is queued. True: on with the next file; false: a message waits for
    /// its answer.
    fn file_made(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        id: FormId,
        d: &mut SendDialog,
        path: String,
        made: Result<SendFile, SendError>,
    ) -> bool {
        match made {
            Ok(file) => {
                if self.send_file(cx, d.channel, file) {
                    if let Some(run) = d.sending.as_mut() {
                        run.sent.push(path);
                    }
                    return true;
                }
                // the connection has gone: this file and those after it are not sent, said
                // once; they stay in the list
                if let Some(run) = d.sending.as_mut() {
                    run.failed = true;
                    run.files.clear();
                    run.retry = None;
                }
                let title = tr!(S::FILE_OPEN_ERROR_TITLE);
                let text = tr!(i18n::form::send_file::NOT_CONNECTED);
                self.ask_on(forms, cx, id, title, text, &[Button::Ok], Self::send_next(id));
                false
            }
            Err(e) => {
                if let Some(run) = d.sending.as_mut() {
                    run.failed = true;
                }
                let title = tr!(S::FILE_OPEN_ERROR_TITLE);
                let text = e.to_string();
                self.ask_on(forms, cx, id, title, &text, &[Button::Ok], Self::send_next(id));
                false
            }
        }
    }

    /// All files of a Fertigstellen done: those queued leave the list; the dialog closes,
    /// or stays open with the others if one was refused or failed.
    fn send_files_end(cx: &mut Context, id: FormId, d: &mut SendDialog) -> Flow {
        let Some(run) = d.sending.take() else { return Flow::Continue };
        let Some(root) = cx.get(id) else { return Flow::Continue };
        let left: Vec<String> = ui::list_items(root, send::FILES)
            .into_iter()
            .filter(|f| !run.sent.contains(f))
            .collect();
        ui::set_list_items(root, send::FILES, &left);
        if run.failed {
            d.update_files(root);
            d.done = !left.is_empty();
            return Flow::Continue;
        }
        d.ask_close = false;
        Flow::Close(DialogResult::Ok)
    }

    /// The answer to a message about a file of send wizard `id`: the next file follows.
    fn send_next(id: FormId) -> impl super::actions::Answer {
        move |app: &mut App, forms: &Forms, cx: &mut Context, _| {
            app.send_resume(forms, cx, id, None)
        }
    }

    /// A message about a file of send wizard `id` answered (`retry`: the answer to "Noch
    /// einmal versuchen?"): the files go on.
    fn send_resume(&mut self, forms: &Forms, cx: &mut Context, id: FormId, retry: Option<bool>) {
        let Some((flow, channel)) = self.with_dialog_at::<SendDialog, _>(id, |app, d| {
            if retry == Some(false)
                && let Some(run) = d.sending.as_mut()
            {
                run.retry = None;
            }
            (app.send_files(forms, cx, id, d), d.channel)
        }) else {
            return;
        };
        if let Flow::Close(r) = flow {
            cx.close(id, r);
        }
        self.update_send_dialogs(cx, channel);
    }

    /// Runs `make` for the send wizard `id` on another thread; meanwhile the windows keep
    /// painting but take no input. Its result comes with `AppEvent::Wake` (`signed`).
    pub(super) fn start_signing(
        &mut self,
        cx: &mut Context,
        id: FormId,
        make: impl FnOnce() -> Made + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send(make());
            wake();
        });
        let mut signing = Signing { form: id, rx, disabled: Vec::new() };
        let open: Vec<FormId> = cx
            .find(main_win::FORM)
            .into_iter()
            .chain([id])
            .chain(self.dialogs.all::<SendDialog>().map(|(id, _)| id))
            .collect();
        for f in open {
            signing.disable(cx, f);
        }
        self.ui.signing = Some(signing);
    }

    /// What is made for a send wizard is queued: a file, then the next file follows; the
    /// text, then the dialog closes. An error is reported, the dialog stays open.
    fn send_made(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        id: FormId,
        d: &mut SendDialog,
        made: Made,
    ) -> Flow {
        match made {
            Made::File(path, r) => {
                if self.file_made(forms, cx, id, d, path, r) {
                    self.send_files(forms, cx, id, d)
                } else {
                    Flow::Continue
                }
            }
            Made::Text(Ok(file)) => {
                if self.send_file(cx, d.channel, file) {
                    d.ask_close = false;
                    return Flow::Close(DialogResult::Ok);
                }
                // the connection has gone: the text is not sent, the dialog keeps it
                let title = tr!(S::FILE_OPEN_ERROR_TITLE);
                let text = tr!(i18n::form::send_file::NOT_CONNECTED);
                self.ask_on(forms, cx, id, title, text, &[Button::Ok], no_answer);
                Flow::Continue
            }
            Made::Text(Err(e)) => {
                let title = tr!(S::FILE_OPEN_ERROR_TITLE);
                self.ask_on(forms, cx, id, title, &e.to_string(), &[Button::Ok], no_answer);
                Flow::Continue
            }
        }
    }

    /// While a send wizard's files or text are signed: keys and closing are refused, the other
    /// input is dropped, and the form it was meant for takes no more input until the end.
    pub(super) fn while_signing(&mut self, cx: &mut Context, event: &AppEvent) -> Option<Flow> {
        let s = self.ui.signing.as_mut()?;
        let flow = match event {
            AppEvent::KeyDown(..) => Flow::UsedUp,
            AppEvent::Control(Event::Close(_)) => Flow::StayOpen,
            AppEvent::Control(_)
            | AppEvent::MouseDown(..)
            | AppEvent::MouseUp(..)
            | AppEvent::DroppedFiles { .. } => Flow::Continue,
            _ => return None,
        };
        s.disable(cx, cx.form());
        Some(flow)
    }

    /// The end of signing (`AppEvent::Wake`): the windows take input again, the wizard comes
    /// to the front, the jobs are queued.
    pub(super) fn signed(&mut self, forms: &Forms, cx: &mut Context) {
        let Some(s) = &self.ui.signing else { return };
        let made = match s.rx.try_recv() {
            Ok(m) => Some(m),
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let Some(s) = self.ui.signing.take() else { return };
        for id in s.disabled {
            if let Some(root) = cx.get(id) {
                root.enabled = true;
            }
        }
        cx.bring_to_front(s.form);
        let Some(made) = made else { return };
        let Some((flow, channel)) = self.with_dialog_at::<SendDialog, _>(s.form, |app, d| {
            (app.send_made(forms, cx, s.form, d, made), d.channel)
        }) else {
            return;
        };
        if let Flow::Close(r) = flow {
            cx.close(s.form, r);
        }
        self.update_send_dialogs(cx, channel);
    }

    // ---------------------------------------------------------------------------------------
    // Templates

    /// The templates of the text before or after. Templates stored by an older version get the
    /// built-in ones they lack appended (and are stored so); new settings have none, so the
    /// built-in ones come in the language the program has now.
    fn templates(&mut self, after: bool) -> Vec<String> {
        let t = if after {
            &mut self.config.templates.send_text_after
        } else {
            &mut self.config.templates.send_text_before
        };
        t.merge_defaults(&built_in_templates(after));
        t.items.clone()
    }

    /// The templates below their button, and "Vorlagen bearbeiten...".
    fn templates_popup(&mut self, cx: &mut Context, after: bool) {
        let prefix = if after { send::TEMPLATE_AFTER_PREFIX } else { send::TEMPLATE_BEFORE_PREFIX };
        let item = |name: String, caption: String| widget::MenuItem {
            name,
            caption,
            ..widget::MenuItem::default()
        };
        let fonts = cx.fonts();
        let mut items: Vec<widget::MenuItem> = self
            .templates(after)
            .iter()
            .enumerate()
            .map(|(i, t)| item(format!("{prefix}{i}"), menu_caption(t, fonts)))
            .collect();
        items.push(widget::MenuItem {
            name: format!("{prefix}{}", send::TEMPLATE_SEPARATOR),
            separator: true,
            ..widget::MenuItem::default()
        });
        let edit = format!("{prefix}{}", send::TEMPLATE_EDIT);
        // with its image of the main window's list
        items.push(widget::MenuItem {
            image_index: Some(EDIT_TEMPLATES_IMAGE),
            ..item(edit, tr!(S::EDIT_TEMPLATES).to_string())
        });
        let menu = widget::PopupMenu {
            name: send::TEMPLATES_POPUP.into(),
            images: Some(main_win::TOOLBAR_IMAGES.into()),
            items,
        };
        let button = if after { send::TEMPLATES_AFTER } else { send::TEMPLATES_BEFORE };
        let Some(r) = abs_rect(cx.root(), button) else { return };
        cx.popup_menu(menu, r.x, r.bottom());
    }

    fn open_templates(&mut self, forms: &Forms, cx: &mut Context, after: bool) {
        let Ok(mut f) = forms.load(templates::FORM, cx.fonts()) else { return };
        // the help on the placeholders, the first template selected
        let help = crate::resources::send_file_variables(forms.lang());
        if let Some(Kind::Edit(e)) = f.find_mut(templates::HELP).map(|c| &mut c.kind) {
            e.rich_text = Some(String::from_utf8_lossy(help).into_owned());
        }
        let items = self.templates(after);
        let width = template_width(&f);
        if let Some(lv) = f.find_mut(templates::TEMPLATES) {
            lv.list.rows =
                items.iter().map(|t| Row::new([short_text(t, width, cx.fonts())])).collect();
            lists::select_row(&mut lv.list, (!items.is_empty()).then_some(0));
        }
        let selected = (!items.is_empty()).then_some(0);
        ui::set_text(&mut f, templates::TEXT, selected.map_or("", |i| items[i].as_str()));
        ui::set_enabled(&mut f, templates::TEXT, selected.is_some());
        self.dialogs.show_modal(cx, f, TemplatesDialog { after, items, selected });
    }

    // ---------------------------------------------------------------------------------------
    // Parts

    /// The parts of the selected file to send.
    fn open_parts(&mut self, forms: &Forms, cx: &mut Context, d: &mut SendDialog) {
        if !ui::enabled(cx.root(), send::PARTS_PROPERTIES) {
            return;
        }
        let Some(i) = cx.root().find(send::PARTS).and_then(|lv| lists::selected_row(&lv.list))
        else {
            return;
        };
        let Some(kb) = SendDialog::part_kb(cx.root()) else { return };
        let Some(e) = d.files.get(i) else { return };
        // more parts than a receiver takes are not listed (nor sent: `sendfile::check`)
        let count = sendfile::part_count(e.size, kb);
        if count > sendfile::MAX_PARTS {
            let title = tr!(S::FILE_OPEN_ERROR_TITLE);
            let text = SendError::TooManyParts(e.name()).to_string();
            self.ask(forms, cx, title, &text, &[Button::Ok], no_answer);
            return;
        }
        let parts = e.parts.clone().unwrap_or_else(|| vec![true; count as usize]);
        let Ok(mut f) = forms.load(parts::FORM, cx.fonts()) else { return };
        // the keys come to the program before the list handles Space
        if let Some(w) = f.window_mut() {
            w.key_preview = true;
        }
        ui::set_caption(&mut f, parts::FILE_NAME, &e.name());
        if let Some(lv) = f.find_mut(parts::PARTS) {
            lv.list.rows = parts
                .iter()
                .enumerate()
                .map(|(n, &on)| {
                    let mut r = Row::new([tr!(i18n::send_file_parts::LIST_ITEM, n + 1)]);
                    r.state = on as u8;
                    r
                })
                .collect();
        }
        let owner = cx.form();
        self.dialogs.show_modal(cx, f, PartsDialog { owner, file: i });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_menu_captions() {
        let fonts = crate::resources::fonts();
        assert_eq!(menu_caption("***end\r\n", &fonts), "***end ");
        assert_eq!(menu_caption("a & b\r\nzweite", &fonts), "a && b zweite");
        assert_eq!(menu_caption("it's", &fonts), "it's");
        // at most 320 pixels: cut in the middle
        let long = menu_caption(&"wort ".repeat(60), &fonts);
        assert!(long.contains("...") && long.starts_with("wort") && long.ends_with("wort "));
        let face = widgets::menu::menu_face(&fonts);
        assert!(face.text_width(&long) <= 320, "{long}");
    }

    /// The short text is the one of the slow way, character for character, also for texts
    /// far too long, without letters, or with no room at all.
    #[test]
    fn short_text_as_the_slow_way_gives_it() {
        let fonts = crate::resources::fonts();
        let face = fonts.dialog(false);
        let texts = [
            String::new(),
            "kurz".to_string(),
            "s rubrik@dl #10 %n (%p/%q)\r\n".to_string(),
            "wort ".repeat(60),
            "i".repeat(400),
            "W".repeat(400),
            "a.-;:!b ".repeat(90),
            "\u{e4}\u{f6}\u{fc} \u{20ac}\u{20ac}\u{20ac}\u{20ac} x".repeat(50),
            (0..700).map(|i| char::from(b'a' + (i % 26) as u8)).collect(),
        ];
        for t in &texts {
            for width in [-5, 0, 1, 7, 20, 33, 100, 101, 320, 446, 2000] {
                assert_eq!(
                    short_text_in(t, width, &face),
                    short_text_slow(t, width, &face),
                    "{width}: {t:?}"
                );
            }
        }
    }

    /// A text of a megabyte is shortened in one pass, not measured once per character.
    #[test]
    fn a_very_long_template_is_shortened_quickly() {
        let fonts = crate::resources::fonts();
        let face = fonts.dialog(false);
        let long = "Paxon 73 de DG1FAZ ".repeat(60_000);
        let started = std::time::Instant::now();
        let short = short_text_in(&long, 446, &face);
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
        assert!(short.starts_with("Paxon 73") && short.contains("...") && short.len() < 200);
        assert!(face.text_width(&short) <= 446);
    }
}
