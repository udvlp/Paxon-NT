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
use paxcore::StatusText;
use widgets::Control;
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow, FormId};

use super::App;
use super::actions::LANGUAGES;
use super::dialogs::Dialog;
use super::ui;
use crate::Forms;
use paxon::forms::languages::id as languages;
use paxon::forms::main::id as main_win;

/// Extras › Sprache: the list of the languages; OK takes the selected one at once.
struct LanguagesDialog;

impl LanguagesDialog {
    fn selected(root: &Control) -> Option<usize> {
        root.find(languages::LANGUAGE_LIST).and_then(|lv| widgets::lists::selected_row(&lv.list))
    }
}

impl Dialog for LanguagesDialog {
    fn event(&mut self, _: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let selected = Self::selected(cx.root()).is_some();
        match event {
            // a double click only on a language
            Event::DoubleClick(n) if n == languages::LANGUAGE_LIST && selected => {
                Flow::Close(DialogResult::Ok)
            }
            // closes only once a language is selected
            Event::Close(_) if !selected => Flow::StayOpen,
            Event::Change(n) if n == languages::LANGUAGE_LIST => {
                ui::set_enabled(cx.root(), languages::OK, selected);
                Flow::Continue
            }
            _ => Flow::Continue,
        }
    }

    /// OK: the choice is stored and the program shows it at once (Paxon asked for a restart).
    fn closed(
        self: Box<Self>,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        if result != DialogResult::Ok {
            return;
        }
        let Some((code, _)) = Self::selected(root).and_then(|i| LANGUAGES.get(i)) else { return };
        // the core's language too (the texts to stations), or this window's alone
        if ui::checked(root, languages::ALSO_CORE) {
            app.config.general.language = code.to_string();
            app.config.display.language.clear();
        } else {
            app.config.display.language = code.to_string();
        }
        if let Some(lang) = Language::from_code(code) {
            app.switch_language(forms, cx, lang);
        }
    }
}

impl App {
    /// Opens the language list.
    pub(super) fn open_languages(&mut self, forms: &Forms, cx: &mut Context) {
        let Ok(mut f) = forms.load(languages::FORM, cx.fonts()) else { return };
        let current = self.config.window_language().to_ascii_uppercase();
        if let Some(lv) = f.find_mut(languages::LANGUAGE_LIST) {
            lv.list.rows = LANGUAGES.iter().map(|(_, n)| widgets::lists::Row::new([*n])).collect();
            let i = LANGUAGES.iter().position(|(c, _)| *c == current).unwrap_or(0);
            widgets::lists::select_row(&mut lv.list, Some(i));
        }
        // a language is selected: OK takes it (also the current one) without a change first
        ui::set_enabled(&mut f, languages::OK, true);
        // the core's language as well while the window has none of its own; a core in the
        // window's process has the window's
        ui::set_checked(&mut f, languages::ALSO_CORE, self.config.display.language.is_empty());
        ui::set_enabled(&mut f, languages::ALSO_CORE, self.core.separate());
        self.dialogs.show_modal(cx, f, LanguagesDialog);
    }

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
            self.model.ports.states.iter().map(|(&no, s)| (no, s.status.text())).collect();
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
            if let Some(s) = self.model.ports.states.get_mut(&no) {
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
            let names: Vec<Option<String>> =
                self.model.channels.iter().map(|c| self.station_name(&c.info.call)).collect();
            if let Some(root) = cx.get(main) {
                for (c, name) in self.model.channels.iter().zip(&names) {
                    Self::update_button(root, &c.info, name.as_deref(), shown);
                }
                self.status_update(root);
            }
        }
        self.update_all_send_dialogs(cx);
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
