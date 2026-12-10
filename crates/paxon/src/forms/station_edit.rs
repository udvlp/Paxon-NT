//! The dialog of a new callsign in the station database.

use super::dsl::{cancel, edit, group, ok, window};
use i18n::Language;
use i18n::form::station_edit as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "station_edit";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const CALL_GROUP: &str = "call_group";
    pub const CALL: &str = "call";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        175,
        90,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        ok(id::OK, tr(t::OK)).at(6, 63, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(90, 63, 79, 23).tab(2),
        group(id::CALL_GROUP, tr(t::CALL_GROUP)).at(6, 6, 163, 52).tab(0).children([edit(
            id::CALL,
        )
        .at(6, 18, 151, 23)
        .font("Fixedsys", -12)
        .tab(0)]),
    ])
    .finish(fonts)
}
