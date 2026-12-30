//! File › Backup: a backup made, one put back, the diagnosis package (not in Paxon 3).

use super::dsl::{button, cancel, check, ctl, group, label, window};
use i18n::Language;
use i18n::form::backup as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "backup";
    pub const MAKE_GROUP: &str = "make_group";
    pub const MAKE_NOTE: &str = "make_note";
    pub const TEXTS: &str = "texts";
    pub const MAILS: &str = "mails";
    pub const KEYS: &str = "keys";
    pub const PASSWORD_LABEL: &str = "password_label";
    pub const PASSWORD: &str = "password";
    pub const REPEAT_LABEL: &str = "repeat_label";
    pub const REPEAT: &str = "repeat";
    pub const MAKE: &str = "make";
    pub const RESTORE_GROUP: &str = "restore_group";
    pub const RESTORE_NOTE: &str = "restore_note";
    pub const RESTORE: &str = "restore";
    pub const DIAGNOSIS_GROUP: &str = "diagnosis_group";
    pub const DIAGNOSIS_NOTE: &str = "diagnosis_note";
    pub const DIAGNOSIS: &str = "diagnosis";
    pub const CLOSE: &str = "close";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let note = |id: &str, text| label(id, tr(text)).transparent().no_accel().wrap();
    let password = |id: &str| {
        ctl(id, Kind::Edit(Edit { password_char: Some('*'), ..Default::default() })).disabled()
    };
    window(
        id::FORM,
        420,
        460,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        group(id::MAKE_GROUP, tr(t::MAKE_GROUP)).at(8, 6, 404, 228).tab(0).children([
            note(id::MAKE_NOTE, t::MAKE_NOTE).at(12, 18, 380, 32),
            check(id::TEXTS, tr(t::TEXTS)).at(12, 58, 380, 17).tab(0),
            check(id::MAILS, tr(t::MAILS)).at(12, 80, 380, 17).tab(1),
            check(id::KEYS, tr(t::KEYS)).at(12, 102, 380, 17).tab(2),
            label(id::PASSWORD_LABEL, tr(t::PASSWORD_LABEL))
                .transparent()
                .focus(id::PASSWORD)
                .at(29, 130, 175, 13),
            password(id::PASSWORD).at(210, 127, 182, 21).tab(3),
            label(id::REPEAT_LABEL, tr(t::REPEAT_LABEL))
                .transparent()
                .focus(id::REPEAT)
                .at(29, 159, 175, 13),
            password(id::REPEAT).at(210, 156, 182, 21).tab(4),
            button(id::MAKE, tr(t::MAKE)).at(242, 193, 150, 23).tab(5),
        ]),
        group(id::RESTORE_GROUP, tr(t::RESTORE_GROUP)).at(8, 240, 404, 85).tab(1).children([
            note(id::RESTORE_NOTE, t::RESTORE_NOTE).at(12, 18, 222, 55),
            button(id::RESTORE, tr(t::RESTORE)).at(242, 50, 150, 23).tab(0),
        ]),
        group(id::DIAGNOSIS_GROUP, tr(t::DIAGNOSIS_GROUP)).at(8, 331, 404, 85).tab(2).children([
            note(id::DIAGNOSIS_NOTE, t::DIAGNOSIS_NOTE).at(12, 18, 222, 55),
            button(id::DIAGNOSIS, tr(t::DIAGNOSIS)).at(242, 50, 150, 23).tab(0),
        ]),
        cancel(id::CLOSE, tr(t::CLOSE)).at(331, 429, 81, 23).tab(3),
    ])
    .finish(fonts)
}
