//! The choice of the parts of a file to send.

use super::*;

/// The part selection of a file of a send wizard.
pub(in crate::app) struct PartsDialog {
    /// The send wizard.
    pub(in crate::app) owner: FormId,
    /// The file, in the wizard's list.
    pub(in crate::app) file: usize,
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
                    &lv.list,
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
            && let Some(lv) = root.find_list(parts::PARTS)
        {
            let parts: Vec<bool> = lv.rows.iter().map(|r| r.check.is_checked()).collect();
            e.parts = if parts.iter().all(|&p| p) { None } else { Some(parts) };
        }
        if let Some(r) = cx.get(self.owner) {
            d.parts_changed(r);
        }
    }
}

/// The selected parts all checked if one of them is not, else all unchecked.
fn toggle_parts(root: &mut Control) {
    let Some(lv) = root.find_list_mut(parts::PARTS) else { return };
    let on = lv.rows.iter().any(|r| r.selected && !r.check.is_checked());
    for r in lv.rows.iter_mut().filter(|r| r.selected) {
        r.check = lists::RowCheck::checked(on);
    }
}

impl App {
    /// The parts of the selected file to send.
    pub(super) fn open_parts(&mut self, forms: &Forms, cx: &mut Context, d: &mut SendDialog) {
        if !ui::enabled(cx.root(), send::PARTS_PROPERTIES) {
            return;
        }
        let Some(i) = cx.root().find_list(send::PARTS).and_then(lists::selected_row) else {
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
        if let Some(lv) = f.find_list_mut(parts::PARTS) {
            lv.rows = parts
                .iter()
                .enumerate()
                .map(|(n, &on)| {
                    let mut r = Row::new([tr!(i18n::send_file_parts::LIST_ITEM, n + 1)]);
                    r.check = lists::RowCheck::checked(on);
                    r
                })
                .collect();
        }
        let owner = cx.form();
        self.dialogs.show_modal(cx, f, PartsDialog { owner, file: i });
    }
}
