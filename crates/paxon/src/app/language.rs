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
//! buttons' hints, the send wizards' captions, the header of the station database, the
//! devices' states as the core worded them) it sets again here.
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
        // the devices' states as the core worded them, "Bereit - host:port"
        let old_states: Vec<(u32, &'static str)> =
            self.ports.iter().map(|(&no, s)| (no, s.status.text())).collect();
        i18n::set_language(to);
        extra.extend(old_names.into_iter().zip(paxon::settings_form::text_kind_names()));
        let text = |s: &str| {
            extra
                .iter()
                .find(|(o, _)| o == s)
                .map(|(_, n)| n.clone())
                .or_else(|| i18n::translate(s, from, to).map(str::to_string))
        };
        for (no, old) in old_states {
            if let Some(s) = self.ports.get_mut(&no) {
                s.text = state_again(&s.text, old, s.status.text(), &text);
            }
        }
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
}

/// A device's state `text` worded with the status `old` ("Listo - host:port") in the new
/// language, with the status `new` ("Pronto - host:port"); the detail after " - ", or a text
/// without the status (an error), as `translate` has it, else as it is.
fn state_again(
    text: &str,
    old: &str,
    new: &str,
    translate: &dyn Fn(&str) -> Option<String>,
) -> String {
    let detail = |d: &str| translate(d).unwrap_or_else(|| d.to_string());
    if text == old {
        new.to_string()
    } else if let Some(d) = text.strip_prefix(old).and_then(|d| d.strip_prefix(" - ")) {
        format!("{new} - {}", detail(d))
    } else {
        detail(text)
    }
}

impl App {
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

#[cfg(test)]
mod tests {
    use super::state_again;

    #[test]
    fn a_device_state_follows_the_language() {
        let tr = |s: &str| (s == "Abriendo el puerto").then(|| "A abrir a porta".to_string());
        assert_eq!(state_again("Listo", "Listo", "Pronto", &tr), "Pronto");
        assert_eq!(
            state_again("Listo - host:10093", "Listo", "Pronto", &tr),
            "Pronto - host:10093"
        );
        assert_eq!(
            state_again("Init - Abriendo el puerto", "Init", "Init", &tr),
            "Init - A abrir a porta"
        );
        assert_eq!(state_again("Abriendo el puerto", "Error", "Erro", &tr), "A abrir a porta");
        assert_eq!(state_again("COM3: Access denied", "Error", "Erro", &tr), "COM3: Access denied");
        assert_eq!(state_again("Listos", "Listo", "Pronto", &tr), "Listos");
    }
}
