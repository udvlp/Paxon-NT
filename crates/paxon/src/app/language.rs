//! Another language while the program runs (Extras / Sprache).
//!
//! Paxon (Delphi) needed a restart for a new language; here it takes effect at once. The
//! language of the messages ([`i18n::set_language`]) and of the forms opened from now on
//! changes, and every open form, modal or not, gets the texts of the new language in place
//! ([`widgets::Control::retranslate`]): the main window with its menus, toolbars, status bar
//! and channel buttons, and the dialogs and windows open beside it (settings, station
//! database, send wizards, device status ...). Nothing is closed or built anew, so what the
//! user typed, selections, scroll positions, the consoles and the places and sizes of the
//! windows stay. The texts the program puts in with values (the status bar, the channel
//! buttons' hints, the send wizards' captions, the header of the station database) it sets
//! again here.
//!
//! What stays as it was: texts typed into the settings dialog while it is open, the program's
//! greeting and end in it as well (the dialog keeps the language it was opened with, so OK
//! still knows them as the program's and they keep following the language, CF-2); texts
//! already sent or written to the consoles; a message box open at that moment whose text has
//! values in it.

use i18n::Language;
use widgets::Control;
use widgets::window::{Context, FormId};

use super::App;
use crate::Forms;
use paxon::forms::main::id as main_win;

impl App {
    /// Switches the program from the language it has to `to`.
    pub(super) fn switch_language(&mut self, forms: &Forms, cx: &mut Context, to: Language) {
        let from = i18n::language();
        if from == to {
            return;
        }
        let fonts = cx.fonts();
        let ids = cx.open_forms();
        // every open form as it is built in the old language, with the program's texts in it
        let olds: Vec<(FormId, Option<Control>)> =
            ids.iter().map(|&id| (id, self.built_form(forms, cx, id))).collect();
        // lists the program fills with texts with values (the names of the texts 1 to 10)
        let mut extra: Vec<(String, String)> = Vec::new();
        let old_names = paxon::settings_form::text_kind_names();
        i18n::set_language(to);
        extra.extend(old_names.into_iter().zip(paxon::settings_form::text_kind_names()));
        let text = |s: &str| {
            extra
                .iter()
                .find(|(o, _)| o == s)
                .map(|(_, n)| n.clone())
                .or_else(|| i18n::translate(s, from, to).map(str::to_string))
        };
        for (id, old) in olds {
            let new = self.built_form(forms, cx, id);
            let Some(root) = cx.get(id) else { continue };
            match (old, new) {
                (Some(old), Some(new)) => root.retranslate(&old, &new, &text),
                // a form the program builds itself (a message box): its texts only
                _ => {
                    let same = root.clone();
                    root.retranslate(&same, &same, &text);
                }
            }
            root.layout(fonts);
        }
        self.texts_with_values(cx);
        super::start::edit_menu_captions();
        crate::crash::set_texts_of(forms, fonts);
    }

    /// Form `id` as the program builds it before it changes it, in the language set now.
    fn built_form(&self, forms: &Forms, cx: &mut Context, id: FormId) -> Option<Control> {
        let fonts = cx.fonts();
        let name = cx.get(id)?.name.clone();
        if name.eq_ignore_ascii_case(main_win::FORM) {
            let mut form = forms.load(main_win::FORM, fonts).ok()?;
            super::build_main_window(&mut form, fonts, &self.config);
            return Some(form);
        }
        forms.live_form(&name, None, fonts).ok()
    }

    /// The texts the program sets with values, again in the language set now.
    fn texts_with_values(&mut self, cx: &mut Context) {
        if let Some(main) = cx.find(main_win::FORM) {
            let shown = self.images.shown;
            let names: Vec<Option<String>> = self
                .infos
                .iter()
                .map(|i| self.shared.db().lookup(&i.call, true).map(|e| e.name.clone()))
                .collect();
            if let Some(root) = cx.get(main) {
                for (info, name) in self.infos.iter().zip(&names) {
                    Self::update_button(root, info, name.as_deref(), shown);
                }
                self.status_update(root);
            }
        }
        let channels: std::collections::BTreeSet<usize> =
            self.ui.send.values().map(|d| d.channel).collect();
        for channel in channels {
            self.update_send_dialogs(cx, channel);
        }
        self.fill_device_status(cx);
        self.station_header_again(cx);
    }
}
