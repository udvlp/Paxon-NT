//! File › Backup, Restore: what the backup chosen holds and what of it is put back (not in
//! Paxon 3).

use super::dsl::{button, cancel, check, ctl, label, window};
use i18n::Language;
use i18n::form::backup_restore as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "backup_restore";
    pub const MADE: &str = "made";
    pub const OWN: &str = "own";
    pub const PASSWORDS: &str = "passwords";
    pub const PASSWORD_LABEL: &str = "password_label";
    pub const PASSWORD: &str = "password";
    pub const UNLOCK: &str = "unlock";
    pub const SETTINGS: &str = "settings";
    pub const STATIONS: &str = "stations";
    pub const TEXTS: &str = "texts";
    pub const MAILS: &str = "mails";
    pub const KEYS: &str = "keys";
    pub const KEYS_NOTE: &str = "keys_note";
    pub const NOTE: &str = "note";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let note = |id: &str, text| label(id, tr(text)).transparent().no_accel().wrap();
    window(
        id::FORM,
        420,
        398,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        // (filled by the program)
        note(id::MADE, t::MADE).at(8, 10, 404, 16),
        note(id::OWN, t::OWN).at(8, 30, 404, 32),
        note(id::PASSWORDS, t::PASSWORDS).at(8, 68, 404, 32),
        label(id::PASSWORD_LABEL, tr(t::PASSWORD_LABEL))
            .transparent()
            .focus(id::PASSWORD)
            .at(8, 111, 150, 13),
        ctl(id::PASSWORD, Kind::Edit(Edit { password_char: Some('*'), ..Default::default() }))
            .at(164, 108, 154, 21)
            .tab(0),
        button(id::UNLOCK, tr(t::UNLOCK)).at(326, 107, 86, 23).tab(1),
        check(id::SETTINGS, tr(t::SETTINGS)).at(8, 144, 404, 17).tab(2),
        check(id::STATIONS, tr(t::STATIONS)).at(8, 166, 404, 17).tab(3),
        check(id::TEXTS, tr(t::TEXTS)).at(8, 188, 404, 17).tab(4),
        check(id::MAILS, tr(t::MAILS)).at(8, 210, 404, 17).tab(5),
        check(id::KEYS, tr(t::KEYS)).at(8, 232, 404, 17).tab(6),
        note(id::KEYS_NOTE, t::KEYS_NOTE).at(25, 253, 387, 48),
        note(id::NOTE, t::NOTE).at(8, 309, 404, 48),
        ctl(
            id::OK,
            Kind::Button(Button { caption: tr(t::OK), default: true, ..Default::default() }),
        )
        .at(245, 367, 81, 23)
        .tab(7),
        cancel(id::CANCEL, tr(t::CANCEL)).at(331, 367, 81, 23).tab(8),
    ])
    .finish(fonts)
}
