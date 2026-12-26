//! The dialog that looks for text in the console of the active channel (not in Paxon 3).
//! It stays open beside the main window: Find next selects the next match, the others have
//! a background while it is open.

use super::dsl::{cancel, check, ctl, edit, group, label, radio, window};
use i18n::Language;
use i18n::form::find as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "find";
    pub const TEXT_LABEL: &str = "text_label";
    pub const TEXT: &str = "text";
    pub const COUNT: &str = "count";
    pub const MATCH_CASE: &str = "match_case";
    pub const DIRECTION: &str = "direction";
    pub const UP: &str = "up";
    pub const DOWN: &str = "down";
    pub const FIND_NEXT: &str = "find_next";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        380,
        121,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            active_control: Some(id::TEXT.into()),
            ..Default::default()
        },
    )
    .children([
        label(id::TEXT_LABEL, tr(t::TEXT_LABEL)).at(8, 11, 80, 13).focus(id::TEXT),
        edit(id::TEXT).at(90, 8, 164, 21).tab(0),
        label(id::COUNT, String::new()).at(90, 33, 164, 13),
        check(id::MATCH_CASE, tr(t::MATCH_CASE)).at(8, 52, 246, 17).tab(1),
        group(id::DIRECTION, tr(t::DIRECTION)).at(8, 73, 246, 42).tab(2).children([
            radio(id::UP, tr(t::UP)).at(10, 18, 110, 17).checked().tab(0),
            radio(id::DOWN, tr(t::DOWN)).at(126, 18, 110, 17).tab(1),
        ]),
        ctl(
            id::FIND_NEXT,
            Kind::Button(Button { caption: tr(t::FIND_NEXT), default: true, ..Default::default() }),
        )
        .at(262, 7, 110, 23)
        .tab(3),
        cancel(id::CANCEL, tr(t::CANCEL)).at(262, 36, 110, 23).tab(4),
    ])
    .finish(fonts)
}
