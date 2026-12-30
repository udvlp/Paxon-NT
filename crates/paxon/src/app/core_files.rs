//! Files over the computer boundary, when the core runs on another computer (Phase 5): a file
//! to send is uploaded to the core's computer first and sent from there; File › Files on the
//! core shows its folders, to fetch what it received; a folder of the settings is chosen there.
//! Every piece goes as a command of its own; the next follows its answer.

use portable::fs::File;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use paxcore::{ChannelNo, Command, FolderEntry, RequestId, SendFile, SendSource};
use widgets::Control;
use widgets::input::Event;
use widgets::lists::{Row, selected_row};
use widgets::window::{Context, Flow, FormId};

use crate::forms::core_files::id;
use i18n::form::core_files as t;

use super::App;
use super::dialogs::Dialog;
use super::ui;
use crate::Forms;

/// The largest piece of an upload.
const PIECE: usize = 256 * 1024;

/// A file on its way to the core's computer, to be sent from there.
struct Upload {
    channel: usize,
    /// The station on the channel: the file is for that one.
    call: String,
    /// Its connection has ended meanwhile ([`Transfers::link_ended`]).
    gone: bool,
    file: SendFile,
    name: String,
    source: Box<dyn Read>,
    size: u64,
    offset: u64,
    upload: u64,
}

/// A file on its way from the core's computer.
struct Download {
    path: String,
    name: String,
    target: PathBuf,
    file: File,
}

/// The uploads and downloads under way, by the request of their last piece.
#[derive(Default)]
pub(super) struct Transfers {
    uploads: HashMap<RequestId, Upload>,
    downloads: HashMap<RequestId, Download>,
    next_upload: u64,
}

impl Transfers {
    /// The connection on `channel` has ended: what is on its way for it is for no later one,
    /// also not of the same station.
    pub(super) fn link_ended(&mut self, channel: usize) {
        for u in self.uploads.values_mut().filter(|u| u.channel == channel) {
            u.gone = true;
        }
    }
}

/// Where a folder chosen on the core's computer goes: an edit of a form (the settings).
#[derive(Clone, Debug)]
pub(super) struct Pick {
    pub form: FormId,
    pub edit: String,
    /// The default folder; empty: not known, which means the default in the edit as well.
    pub default: String,
}

/// The open dialog: the folder shown (empty: the places), its entries and the request
/// answered by them.
struct FilesDialog {
    path: String,
    entries: Vec<FolderEntry>,
    asked: Option<RequestId>,
    pick: Option<Pick>,
}

/// The separator of the core's paths, as `path` shows it.
fn separator(path: &str) -> char {
    if path.contains('\\') && !path.starts_with('/') { '\\' } else { '/' }
}

/// `name` in the folder `path` of the core's computer (in the places: `name` is the path).
fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        return name.into();
    }
    let sep = separator(path);
    if path.ends_with(['/', '\\']) { format!("{path}{name}") } else { format!("{path}{sep}{name}") }
}

/// The folder above `path`; empty (the places) above a root.
fn parent(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    match trimmed.rfind(['/', '\\']) {
        // a root ("/", "C:\"): the places
        _ if trimmed.is_empty() || trimmed.ends_with(':') => String::new(),
        Some(0) => "/".into(),
        Some(i) if trimmed[..i].ends_with(':') => trimmed[..=i].into(),
        Some(i) => trimmed[..i].into(),
        None => String::new(),
    }
}

/// A place to start from with what it is: the folder of the received files, the home folder
/// (what is neither that nor a drive or `/`).
fn place_text(place: &str, received: &str) -> String {
    let plain = |p: &str| p.trim_end_matches(['/', '\\']).to_string();
    let what = if !received.is_empty() && plain(place) == plain(received) {
        t::PLACE_RECEIVED
    } else if parent(place).is_empty() {
        return place.into();
    } else {
        t::PLACE_HOME
    };
    format!("{place} ({})", what.text())
}

/// A size as the list shows it.
fn size_text(bytes: u64) -> String {
    match bytes {
        b if b < 1024 => format!("{b} B"),
        b if b < 1024 * 1024 => format!("{} KB", b.div_ceil(1024)),
        b => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
    }
}

/// How far, in percent ("45 %").
fn percent(done: u64, size: u64) -> String {
    format!("{}\u{a0}%", done.saturating_mul(100).checked_div(size).unwrap_or(100))
}

impl FilesDialog {
    fn selected(&self, root: &Control) -> Option<&FolderEntry> {
        let i = root.find_list(id::LIST).and_then(selected_row)?;
        self.entries.get(i)
    }

    fn update(&self, root: &mut Control) {
        let selected = self.selected(root);
        let take = match &self.pick {
            // a folder: the one selected, else the one shown
            Some(_) => {
                selected.is_none_or(|e| e.folder) && (selected.is_some() || !self.path.is_empty())
            }
            None => selected.is_some(),
        };
        let button = if self.pick.is_some() { id::CHOOSE } else { id::TAKE };
        ui::set_enabled(root, button, take);
        ui::set_enabled(root, id::UP, !self.path.is_empty());
    }
}

impl Dialog for FilesDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let open = |app: &mut App, d: &mut FilesDialog, path: String| {
            let request = app.new_request();
            d.asked = Some(request);
            app.core.send(Command::ListFolder { request, path });
        };
        match event {
            Event::Click(n) if n == id::UP => {
                let up = parent(&self.path);
                open(app, self, up);
            }
            Event::DoubleClick(n) if n == id::LIST => {
                if let Some(e) = self.selected(cx.root()).filter(|e| e.folder) {
                    let path = join(&self.path, &e.name);
                    open(app, self, path);
                } else if self.pick.is_none() {
                    return self.take(app, cx);
                }
            }
            Event::Click(n) if n == id::TAKE || n == id::CHOOSE => return self.take(app, cx),
            Event::Click(n) if n == id::DEFAULT => {
                if let Some(pick) = &self.pick {
                    if let Some(root) = cx.get(pick.form) {
                        ui::set_text(root, &pick.edit, &pick.default);
                    }
                    return Flow::Close(widgets::widget::DialogResult::Ok);
                }
            }
            _ => {}
        }
        self.update(cx.root());
        Flow::Continue
    }
}

impl FilesDialog {
    /// Download / Choose this folder: a folder selected is opened (to download) or chosen;
    /// a file selected is fetched into a file of this computer.
    fn take(&mut self, app: &mut App, cx: &mut Context) -> Flow {
        let selected = self.selected(cx.root()).cloned();
        if let Some(pick) = self.pick.clone() {
            let chosen = match selected.filter(|e| e.folder) {
                Some(e) => join(&self.path, &e.name),
                None => self.path.clone(),
            };
            if chosen.is_empty() {
                return Flow::Continue;
            }
            if let Some(root) = cx.get(pick.form) {
                ui::set_text(root, &pick.edit, &chosen);
            }
            return Flow::Close(widgets::widget::DialogResult::Ok);
        }
        let Some(e) = selected else { return Flow::Continue };
        if e.folder {
            let request = app.new_request();
            self.asked = Some(request);
            app.core.send(Command::ListFolder { request, path: join(&self.path, &e.name) });
            return Flow::Continue;
        }
        let dir = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_default();
        let title = t::DOWNLOAD.text().replace(['&', '.'], "");
        if let Some(target) = app.ui.host.pick_save(&title, &dir, &e.name, "") {
            let path = join(&self.path, &e.name);
            app.start_download(cx, path, e.name.clone(), target);
        }
        Flow::Continue
    }
}

/// Where `target` is, as the user finds it: a page hands the file to the browser, which has a
/// folder of its own for it.
fn saved_as(target: &Path) -> String {
    let page = cfg!(target_family = "wasm");
    let name = target.file_name().filter(|_| page).map(Path::new);
    name.unwrap_or(target).to_string_lossy().into_owned()
}

impl App {
    /// The uploads, the downloads and the folder asked for get no answer (the connection to
    /// the core was made anew without what came meanwhile): they end with `text` (CC-17).
    pub(super) fn files_lost(&mut self, cx: &mut Context, text: &str) {
        let uploads: Vec<Upload> = self.files.uploads.drain().map(|(_, u)| u).collect();
        let downloads: Vec<Download> = self.files.downloads.drain().map(|(_, d)| d).collect();
        let any = !uploads.is_empty() || !downloads.is_empty();
        let computer = self.remote_core_name().unwrap_or_default();
        for u in uploads {
            self.ui.add_report(i18n::tr!(t::UPLOAD_FAILED, &u.name, &computer, text));
        }
        for d in downloads {
            drop(d.file);
            let _ = portable::fs::remove_file(&d.target);
            self.ui.add_report(i18n::tr!(t::DOWNLOAD_FAILED, &d.name, text));
        }
        if any {
            self.show_files_progress(cx, None);
        }
        if let Some((form, d)) = self.dialogs.find_mut::<FilesDialog>()
            && d.asked.take().is_some()
            && let Some(root) = cx.get(form)
        {
            ui::set_caption(root, id::NOTE, text);
        }
    }

    /// Whether the core runs on another computer (its files are not this computer's).
    pub(super) fn remote_core(&self) -> bool {
        self.core.link_state().is_some_and(|l| !l.local)
    }

    /// File › Files on …; with `pick`, to choose a folder there for a form's edit.
    pub(super) fn open_core_files(&mut self, forms: &Forms, cx: &mut Context, pick: Option<Pick>) {
        if !self.remote_core() {
            return;
        }
        let mut d = match forms.live_form(id::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => return crate::log::error(format_args!("{}: {e}", id::FORM)),
        };
        // a folder chosen starts where the edit is
        let start = match &pick {
            Some(p) => cx.get(p.form).map(|r| ui::text(r, &p.edit).trim().to_string()),
            None => None,
        };
        if pick.is_some() {
            for (name, shown) in [(id::TAKE, false), (id::CHOOSE, true), (id::DEFAULT, true)] {
                if let Some(c) = d.find_mut(name) {
                    c.visible = shown;
                }
            }
        }
        if let Some(w) = d.window_mut() {
            w.caption = i18n::tr!(t::TITLE, &self.remote_core_name().unwrap_or_default());
        }
        let request = self.new_request();
        let dialog =
            FilesDialog { path: String::new(), entries: Vec::new(), asked: Some(request), pick };
        dialog.update(&mut d);
        self.dialogs.show_modal(cx, d, dialog);
        self.core.send(Command::ListFolder { request, path: start.unwrap_or_default() });
    }

    /// The core has told a folder: shown if the dialog still waits for it.
    pub(super) fn folder_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        path: String,
        entries: Vec<FolderEntry>,
        error: String,
    ) {
        let computer = self.remote_core_name().unwrap_or_default();
        let received = match self.config.files.receive.trim() {
            "" => self.core_folders.as_ref().map(|f| f.receive.clone()).unwrap_or_default(),
            set => set.to_string(),
        };
        let Some((form, d)) = self.dialogs.find_mut::<FilesDialog>() else { return };
        if d.asked != Some(request) {
            return;
        }
        let Some(root) = cx.get(form) else { return };
        // a folder that cannot be read leaves the one shown
        if !error.is_empty() && !d.entries.is_empty() {
            ui::set_caption(root, id::NOTE, &error);
            return;
        }
        if let Some(lv) = root.find_list_mut(id::LIST) {
            lv.rows = entries
                .iter()
                .map(|e| {
                    let size = if e.folder { String::new() } else { size_text(e.size) };
                    let name = if path.is_empty() {
                        place_text(&e.name, &received)
                    } else {
                        e.name.clone()
                    };
                    Row::new([name.as_str(), size.as_str(), e.modified.as_str()])
                })
                .collect();
            widgets::lists::select_row(lv, None);
        }
        // the places, above `/` and the drives: the computer
        let shown = if path.is_empty() { computer } else { path.clone() };
        ui::set_caption(root, id::PATH, &shown);
        ui::set_caption(root, id::NOTE, &error);
        d.path = path;
        d.entries = entries;
        d.asked = None;
        d.update(root);
    }

    /// Puts `file` into the send queue of the channel through an upload to the core's
    /// computer, if it is a file of this one and the core runs on another; false: not so
    /// (the file goes as it is).
    pub(super) fn upload_to_send(
        &mut self,
        cx: &mut Context,
        channel: usize,
        file: &SendFile,
    ) -> bool {
        let SendSource::File { path, .. } = &file.source else { return false };
        if !self.remote_core() {
            return false;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let opened = File::open(path).and_then(|f| Ok((f.metadata()?.len(), f)));
        let (size, source) = match opened {
            Ok(o) => o,
            Err(e) => {
                let computer = self.remote_core_name().unwrap_or_default();
                self.ui.add_report(i18n::tr!(t::UPLOAD_FAILED, &name, &computer, &e.to_string()));
                return true;
            }
        };
        self.upload(cx, channel, file.clone(), name, Box::new(source), size);
        true
    }

    /// Puts `file` into the send queue of the channel, its contents `data` made by the window
    /// and uploaded to the core first (also one on this computer: it keeps the file until it
    /// is sent).
    pub(super) fn send_data(
        &mut self,
        cx: &mut Context,
        channel: usize,
        file: SendFile,
        name: String,
        data: std::sync::Arc<[u8]>,
    ) {
        let size = data.len() as u64;
        self.upload(cx, channel, file, name, Box::new(std::io::Cursor::new(data)), size);
    }

    fn upload(
        &mut self,
        cx: &mut Context,
        channel: usize,
        file: SendFile,
        name: String,
        source: Box<dyn Read>,
        size: u64,
    ) {
        self.files.next_upload += 1;
        let upload = self.files.next_upload;
        let call = self.model.info(channel).map(|i| i.call.clone()).unwrap_or_default();
        let u = Upload { channel, call, gone: false, file, name, source, size, offset: 0, upload };
        self.next_piece(cx, u);
    }

    /// Sends the next piece of `u`.
    fn next_piece(&mut self, cx: &mut Context, mut u: Upload) {
        let mut data = Vec::with_capacity(PIECE.min(u.size as usize));
        if let Err(e) = (&mut u.source).take(PIECE as u64).read_to_end(&mut data) {
            let computer = self.remote_core_name().unwrap_or_default();
            self.ui.add_report(i18n::tr!(t::UPLOAD_FAILED, &u.name, &computer, &e.to_string()));
            self.show_files_progress(cx, None);
            return;
        }
        let offset = u.offset;
        u.offset += data.len() as u64;
        let last = u.offset >= u.size || data.is_empty();
        let progress = i18n::tr!(t::UPLOADING, &u.name, &percent(offset, u.size));
        self.show_files_progress(cx, Some(progress));
        let request = self.new_request();
        let command =
            Command::Upload { request, upload: u.upload, name: u.name.clone(), offset, data, last };
        self.files.uploads.insert(request, u);
        self.core.send(command);
    }

    /// The core has written a piece of an upload: the next, or the file is sent from where it
    /// is now.
    pub(super) fn uploaded(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        path: String,
        error: String,
    ) {
        let Some(mut u) = self.files.uploads.remove(&request) else { return };
        if !error.is_empty() {
            let computer = self.remote_core_name().unwrap_or_default();
            self.ui.add_report(i18n::tr!(t::UPLOAD_FAILED, &u.name, &computer, &error));
            self.show_files_progress(cx, None);
            return;
        }
        if path.is_empty() {
            return self.next_piece(cx, u);
        }
        self.show_files_progress(cx, None);
        if let SendSource::File { path: p, .. } = &mut u.file.source {
            *p = PathBuf::from(path);
        }
        // the station may have gone meanwhile, and another one be on the channel
        let there = !u.gone
            && self.model.connected(u.channel)
            && self.model.info(u.channel).is_some_and(|i| i.call == u.call);
        match ChannelNo::new(u.channel).filter(|_| there) {
            Some(channel) => {
                self.core.send(Command::SendFile { channel, file: u.file });
            }
            None => {
                self.ui.add_report(i18n::tr!(t::NOT_SENT, &u.name, &u.call));
                (self.wake)();
            }
        }
    }

    /// Fetches the file `path` of the core's computer into `target`.
    fn start_download(&mut self, cx: &mut Context, path: String, name: String, target: PathBuf) {
        let file = match File::create(&target) {
            Ok(f) => f,
            Err(e) => {
                self.ui.add_report(i18n::tr!(t::DOWNLOAD_FAILED, &name, &e.to_string()));
                return;
            }
        };
        let request = self.new_request();
        self.show_files_progress(cx, Some(i18n::tr!(t::DOWNLOADING, &name, &percent(0, 1))));
        self.core.send(Command::Download { request, path: path.clone(), offset: 0 });
        self.files.downloads.insert(request, Download { path, name, target, file });
    }

    /// A piece of a download has come: written, the next asked for, or the file is complete.
    pub(super) fn downloaded(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        offset: u64,
        size: u64,
        data: Vec<u8>,
        error: String,
    ) {
        let Some(mut d) = self.files.downloads.remove(&request) else { return };
        let written = if error.is_empty() {
            d.file.write_all(&data).map_err(|e| e.to_string())
        } else {
            Err(error)
        };
        if let Err(e) = written {
            drop(d.file);
            let _ = portable::fs::remove_file(&d.target);
            self.ui.add_report(i18n::tr!(t::DOWNLOAD_FAILED, &d.name, &e));
            self.show_files_progress(cx, None);
            return;
        }
        let done = offset + data.len() as u64;
        if data.is_empty() || done >= size {
            let _ = d.file.flush();
            self.show_files_progress(cx, None);
            let note = i18n::tr!(t::DOWNLOADED, &saved_as(&d.target));
            if let Some((form, _)) = self.dialogs.find_mut::<FilesDialog>()
                && let Some(root) = cx.get(form)
            {
                ui::set_caption(root, id::NOTE, &note);
            }
            return;
        }
        let progress = i18n::tr!(t::DOWNLOADING, &d.name, &percent(done, size));
        self.show_files_progress(cx, Some(progress));
        let next = self.new_request();
        self.core.send(Command::Download { request: next, path: d.path.clone(), offset: done });
        self.files.downloads.insert(next, d);
    }

    /// The note of the files dialog, while it is open, shows how far an upload or download
    /// is; None: nothing again.
    fn show_files_progress(&mut self, cx: &mut Context, text: Option<String>) {
        if let Some((form, _)) = self.dialogs.find_mut::<FilesDialog>()
            && let Some(root) = cx.get(form)
        {
            ui::set_caption(root, id::NOTE, &text.unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_of_the_core_go_up_and_down() {
        assert_eq!(join("", "/home/pi"), "/home/pi");
        assert_eq!(join("/home/pi", "Empfang"), "/home/pi/Empfang");
        assert_eq!(join("/", "home"), "/home");
        assert_eq!(join(r"C:\Users\ulf", "Downloads"), r"C:\Users\ulf\Downloads");
        assert_eq!(join(r"C:\", "Users"), r"C:\Users");
        assert_eq!(parent("/home/pi"), "/home");
        assert_eq!(parent("/home"), "/");
        assert_eq!(parent("/"), "");
        assert_eq!(parent(r"C:\Users\ulf"), r"C:\Users");
        assert_eq!(parent(r"C:\Users"), r"C:\");
        assert_eq!(parent(r"C:\"), "");
        assert_eq!(size_text(10), "10 B");
        assert_eq!(size_text(1500), "2 KB");
        assert_eq!(size_text(3 * 1024 * 1024), "3.0 MB");
    }
}
