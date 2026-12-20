//! The core switcher, Add another computer: a core on another computer for the switcher's
//! favourites, its short name and how it is reached (its address or its relay and core ID, and
//! the name and text of the key it gave this client; all of it from an access line pasted in).

use super::dsl::{button, cancel, edit, label, ok, window};
use i18n::Language;
use i18n::form::core_connection as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "core_connection";
    pub const SHORT_NAME_LABEL: &str = "short_name_label";
    pub const SHORT_NAME: &str = "short_name";
    pub const ACCESS_LABEL: &str = "access_label";
    pub const ACCESS: &str = "access";
    pub const QR_PICTURE: &str = "qr_picture";
    pub const ADDRESS_LABEL: &str = "address_label";
    pub const ADDRESS: &str = "address";
    pub const NAME_LABEL: &str = "name_label";
    pub const NAME: &str = "name";
    pub const KEY_LABEL: &str = "key_label";
    pub const KEY: &str = "key";
    pub const RELAY_LABEL: &str = "relay_label";
    pub const RELAY: &str = "relay";
    pub const CORE_LABEL: &str = "core_label";
    pub const CORE: &str = "core";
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
        340,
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
        label(id::SHORT_NAME_LABEL, tr(t::SHORT_NAME_LABEL))
            .transparent()
            .focus(id::SHORT_NAME)
            .at(26, 10, 526, 13),
        edit(id::SHORT_NAME).at(26, 25, 220, 21).tab(0),
        label(id::ACCESS_LABEL, tr(t::ACCESS_LABEL))
            .transparent()
            .focus(id::ACCESS)
            .at(26, 58, 526, 13),
        edit(id::ACCESS).at(26, 73, 400, 21).tab(2),
        button(id::QR_PICTURE, tr(t::QR_PICTURE)).at(432, 72, 120, 23).tab(3),
        label(id::ADDRESS_LABEL, tr(t::ADDRESS_LABEL))
            .transparent()
            .focus(id::ADDRESS)
            .at(26, 102, 220, 13),
        edit(id::ADDRESS).at(26, 117, 220, 21).tab(4),
        label(id::NAME_LABEL, tr(t::NAME_LABEL))
            .transparent()
            .focus(id::NAME)
            .at(256, 102, 200, 13),
        edit(id::NAME).at(256, 117, 160, 21).tab(5),
        label(id::RELAY_LABEL, tr(t::RELAY_LABEL))
            .transparent()
            .focus(id::RELAY)
            .at(26, 146, 220, 13),
        edit(id::RELAY).at(26, 161, 220, 21).tab(6),
        label(id::CORE_LABEL, tr(t::CORE_LABEL))
            .transparent()
            .focus(id::CORE)
            .at(256, 146, 296, 13),
        edit(id::CORE).at(256, 161, 296, 21).font("Courier New", -12).tab(7),
        label(id::KEY_LABEL, tr(t::KEY_LABEL)).transparent().focus(id::KEY).at(26, 190, 200, 13),
        edit(id::KEY).at(26, 205, 526, 21).font("Courier New", -12).tab(8),
        label(id::NOTE, tr(t::NOTE)).transparent().wrap().at(26, 236, 526, 64),
        ok(id::OK, tr(t::OK)).at(389, 309, 79, 23).tab(9),
        cancel(id::CANCEL, tr(t::CANCEL)).at(473, 309, 79, 23).tab(10),
    ])
    .finish(fonts)
}
