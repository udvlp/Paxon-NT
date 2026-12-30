//! Fertigstellen: the files or the text made (signed by gpg or packed on a thread of its own) and
//! queued one after the other.

use portable::time::SystemTime;
use std::io::Read;

use super::*;

impl ToSend {
    /// The file `entry` of the list, opened as `file`; `zip`: as ZIP file if that is smaller.
    fn opened(
        entry: &FileEntry,
        mut file: portable::fs::File,
        zip: bool,
        opts: &Options,
    ) -> Result<ToSend, SendError> {
        if zip {
            let failed = |e| SendError::Open(entry.name(), e);
            let mut data = Vec::new();
            file.read_to_end(&mut data).map_err(failed)?;
            let time = file.metadata().and_then(|m| m.modified()).ok();
            if let Some(made) = zipped(&entry.name(), &data, time) {
                return Ok(ToSend::with(entry, made, opts));
            }
        }
        Ok(ToSend { file: sendfile::opened_file(entry, file, opts)?, made: None })
    }

    /// A file made of `entry`: `data`, sent as `name`, or as ZIP file.
    fn made(entry: &FileEntry, name: String, data: Arc<[u8]>, zip: bool, opts: &Options) -> ToSend {
        let packed = if zip { zipped(&name, &data, None) } else { None };
        ToSend::with(entry, packed.unwrap_or((name, data)), opts)
    }

    fn with(entry: &FileEntry, made: (String, Arc<[u8]>), opts: &Options) -> ToSend {
        let file = sendfile::made_file(entry, PathBuf::from(&made.0), opts);
        ToSend { file, made: Some(made) }
    }
}

/// `data` as ZIP file "name.zip", if that is smaller; `time`: the file's.
fn zipped(name: &str, data: &[u8], time: Option<SystemTime>) -> Option<(String, Arc<[u8]>)> {
    let time = time
        .and_then(|t| jiff::ZonedDateTime::try_from(portable::time::to_std(t)).ok())
        .unwrap_or_else(jiff::ZonedDateTime::now);
    let zip = paxon_backup::archive::pack(name, data, time.datetime())?;
    let name = Path::new(name).with_extension("zip");
    Some((name.to_string_lossy().into_owned(), zip.into()))
}

impl App {
    /// Fertigstellen: the history and PGP settings kept, the files (or the text) queued; on
    /// an error the dialog stays open with what was not sent.
    pub(super) fn send_done(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        d: &mut SendDialog,
    ) -> Flow {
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
                zip: sendfile::takes_binary(opts.protocol) && ui::checked(root, send::ZIP),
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
            let path = entry.path.to_string_lossy().to_string();
            let zip =
                run.zip && entry.parts.is_none() && entry.size <= paxon_backup::archive::MAX_SIZE;
            // made by the program: nothing to open
            if let Some(m) = d.made.get(&path).cloned() {
                let opts = run.opts.clone();
                self.start_signing(cx, id, move || {
                    Made::File(path, Ok(ToSend::made(&entry, m.name, m.data, zip, &opts)))
                });
                return Flow::Continue;
            }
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
            let opts = run.opts.clone();
            if zip || opts.pgp.is_some() {
                self.start_signing(cx, id, move || {
                    Made::File(path, ToSend::opened(&entry, file, zip, &opts))
                });
                return Flow::Continue;
            }
            let made = ToSend::opened(&entry, file, false, &opts);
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
        made: Result<ToSend, SendError>,
    ) -> bool {
        match made {
            Ok(ToSend { file, made }) => {
                let queued = match made {
                    Some((name, data)) if self.model.connected(d.channel) => {
                        self.send_data(cx, d.channel, file, name, data);
                        true
                    }
                    Some(_) => false,
                    None => self.send_file(cx, d.channel, file),
                };
                if queued {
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
    fn send_next(id: FormId) -> impl crate::app::actions::Answer {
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
    pub(in crate::app) fn start_signing(
        &mut self,
        cx: &mut Context,
        id: FormId,
        make: impl FnOnce() -> Made + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        let wake = self.wake.clone();
        let _ = portable::work("signing", move || {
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
    pub(in crate::app) fn while_signing(
        &mut self,
        cx: &mut Context,
        event: &AppEvent,
    ) -> Option<Flow> {
        let s = self.ui.signing.as_mut()?;
        let flow = match event {
            AppEvent::KeyDown(..) => Flow::UsedUp,
            AppEvent::Control(Event::Close(_)) => Flow::StayOpen,
            AppEvent::Control(_)
            | AppEvent::MouseDown(..)
            | AppEvent::MouseUp(..)
            | AppEvent::DroppedFiles { .. }
            | AppEvent::DroppedText { .. }
            | AppEvent::DragOver { .. } => Flow::Continue,
            _ => return None,
        };
        s.disable(cx, cx.form());
        Some(flow)
    }

    /// The end of signing (`AppEvent::Wake`): the windows take input again, the wizard comes
    /// to the front, the jobs are queued.
    pub(in crate::app) fn signed(&mut self, forms: &Forms, cx: &mut Context) {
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
}
