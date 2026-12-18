//! File › Core connection: whether the window runs on the core of this computer or on one on
//! another computer (its address, and the name and text of the key it gave this client).

use super::dsl::{cancel, edit, label, ok, radio, window};
use i18n::Language;
use i18n::form::core_connection as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "core_connection";
    pub const LOCAL: &str = "local";
    pub const REMOTE: &str = "remote";
    pub const ADDRESS_LABEL: &str = "address_label";
    pub const ADDRESS: &str = "address";
    pub const NAME_LABEL: &str = "name_label";
    pub const NAME: &str = "name";
    pub const KEY_LABEL: &str = "key_label";
    pub const KEY: &str = "key";
    pub const NOTE: &str = "note";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        560,
        236,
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
        radio(id::LOCAL, tr(t::LOCAL)).at(8, 10, 540, 17).tab(0),
        radio(id::REMOTE, tr(t::REMOTE)).at(8, 32, 540, 17).tab(1),
        label(id::ADDRESS_LABEL, tr(t::ADDRESS_LABEL))
            .transparent()
            .focus(id::ADDRESS)
            .at(26, 58, 220, 13),
        edit(id::ADDRESS).at(26, 73, 220, 21).tab(2),
        label(id::NAME_LABEL, tr(t::NAME_LABEL)).transparent().focus(id::NAME).at(256, 58, 200, 13),
        edit(id::NAME).at(256, 73, 160, 21).tab(3),
        label(id::KEY_LABEL, tr(t::KEY_LABEL)).transparent().focus(id::KEY).at(26, 102, 200, 13),
        edit(id::KEY).at(26, 117, 526, 21).font("Courier New", -12).tab(4),
        label(id::NOTE, tr(t::NOTE)).transparent().wrap().at(26, 148, 526, 42),
        ok(id::OK, tr(t::OK)).at(389, 205, 79, 23).tab(5),
        cancel(id::CANCEL, tr(t::CANCEL)).at(473, 205, 79, 23).tab(6),
    ])
    .finish(fonts)
}
