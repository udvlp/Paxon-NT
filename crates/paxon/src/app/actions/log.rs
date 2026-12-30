//! The log of a channel: a file the console text is written to as it comes.

use super::*;

/// The text of a log: CR LF line ends, code page 1252.
pub(super) fn log_bytes(text: &str) -> Vec<u8> {
    let mut s = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\r' => {}
            '\n' => s.push_str("\r\n"),
            c => s.push(c),
        }
    }
    transfer::to_ansi(&s)
}

impl App {
    /// Ends the log, or asks for a file and starts one with the selected text.
    pub(super) fn save(&mut self, forms: &Forms, cx: &mut Context, no: usize) {
        let Some(c) = self.model.channel_ui_mut(no) else { return };
        if c.log.take().is_some() {
            return;
        }
        let name = match self.model.info(no).filter(|_| self.has_connection(no)) {
            Some(i) => format!("{}.txt", i.call),
            None => format!("{}.txt", tr!(i18n::channel::CHANNEL, no)),
        };
        let dir = self.folders().reception;
        let Some(mut path) = self.ui.host.pick_save(
            tr!(i18n::channel::SAVE_DIALOG_TITLE),
            &dir,
            &name,
            tr!(i18n::channel::SAVE_DIALOG_FILTER),
        ) else {
            return;
        };
        // `txt` without an extension
        if path.extension().is_none() {
            path.set_extension("txt");
        }
        if portable::fs::is_there(&path) {
            let Ok(mut form) = forms.load(overwrite::FORM, cx.fonts()) else {
                return;
            };
            let file =
                path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if let Some(l) = form.find_mut(overwrite::MESSAGE) {
                l.set_caption(&tr!(i18n::channel::OVERWRITE_OR_APPEND, file));
            }
            let answer = move |app: &mut App, forms: &Forms, cx: &mut Context, r| {
                if r == DialogResult::Yes || r == DialogResult::No {
                    app.start_log(forms, cx, no, path, r == DialogResult::No)
                }
            };
            self.dialogs.show_modal(cx, form, Question(Box::new(answer)));
        } else {
            self.start_log(forms, cx, no, path, false);
        }
    }

    /// Opens the log (appending or not) and writes the selected text; a selection that does
    /// not reach the end closes the file again.
    fn start_log(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        no: usize,
        path: PathBuf,
        append: bool,
    ) {
        let file = portable::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&path);
        let mut file = match file {
            Ok(f) => f,
            Err(_) => {
                self.ask(
                    forms,
                    cx,
                    tr!(i18n::channel::SAVE_DIALOG_TITLE),
                    tr!(i18n::channel::FILE_ERROR),
                    &[Button::Ok],
                    no_answer,
                );
                return;
            }
        };
        let console = self.console_of(no);
        let Some(main) = cx.find(main_win::FORM) else { return };
        let (text, continued) =
            match cx.get(main).and_then(|r| r.find_mut(&console)).and_then(|c| c.console_mut()) {
                Some(buf) => {
                    let s = buf.selection();
                    let text = buf.selected_text();
                    buf.unselect();
                    (text, s.is_some_and(|s| s.bottom >= buf.rows as i32))
                }
                None => (String::new(), false),
            };
        let _ = file.write_all(&transfer::to_ansi(&text));
        if (text.is_empty() || continued)
            && let Some(c) = self.model.channel_ui_mut(no)
        {
            c.log = Some((path, file));
        }
        if let Some(root) = cx.get(main) {
            self.status_update(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_lines_end_with_cr_lf() {
        assert_eq!(log_bytes("a\nb\r\nä"), b"a\r\nb\r\n\xe4");
    }
}
