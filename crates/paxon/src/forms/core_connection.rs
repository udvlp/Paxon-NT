//! The core switcher, Add another computer (and Manage, Change access): a core on another
//! computer for the switcher's favourites, its short name and its access line (or a QR picture
//! of it), and what the line holds; By hand opens the fields of the line below it: the address,
//! the relay and core ID, the name and text of the key it gave this client. The form is laid out
//! with them shown; the dialog starts without them, [`HAND_HEIGHT`] lower.

use super::dsl::{anchor, button, cancel, edit, label, ok, window};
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
    pub const HOLDS: &str = "holds";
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
    pub const BY_HAND: &str = "by_hand";
    pub const ANYWAY: &str = "anyway";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The size of the form with the fields of By hand.
pub const WIDTH: i32 = 560;
pub const HEIGHT: i32 = 388;
/// How much lower the dialog is without them.
pub const HAND_HEIGHT: i32 = 144;

/// The controls shown with By hand only.
pub const HAND: &[&str] = &[
    id::ADDRESS_LABEL,
    id::ADDRESS,
    id::NAME_LABEL,
    id::NAME,
    id::RELAY_LABEL,
    id::RELAY,
    id::CORE_LABEL,
    id::CORE,
    id::KEY_LABEL,
    id::KEY,
];

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        WIDTH,
        HEIGHT,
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
        edit(id::SHORT_NAME).at(26, 29, 220, 21).tab(0),
        label(id::ACCESS_LABEL, tr(t::ACCESS_LABEL))
            .transparent()
            .focus(id::ACCESS)
            .at(26, 62, 526, 13),
        edit(id::ACCESS).at(26, 81, 400, 21).tab(1),
        button(id::QR_PICTURE, tr(t::QR_PICTURE)).at(432, 80, 120, 23).tab(2),
        label(id::HOLDS, String::new()).transparent().no_accel().at(26, 110, 526, 13),
        label(id::ADDRESS_LABEL, tr(t::ADDRESS_LABEL))
            .transparent()
            .focus(id::ADDRESS)
            .at(26, 138, 220, 13),
        edit(id::ADDRESS).at(26, 157, 220, 21).tab(3),
        label(id::NAME_LABEL, tr(t::NAME_LABEL))
            .transparent()
            .focus(id::NAME)
            .at(256, 138, 200, 13),
        edit(id::NAME).at(256, 157, 160, 21).tab(4),
        label(id::RELAY_LABEL, tr(t::RELAY_LABEL))
            .transparent()
            .focus(id::RELAY)
            .at(26, 186, 220, 13),
        edit(id::RELAY).at(26, 205, 220, 21).tab(5),
        label(id::CORE_LABEL, tr(t::CORE_LABEL))
            .transparent()
            .focus(id::CORE)
            .at(256, 186, 296, 13),
        edit(id::CORE).at(256, 205, 296, 21).font("Courier New", -12).tab(6),
        label(id::KEY_LABEL, tr(t::KEY_LABEL)).transparent().focus(id::KEY).at(26, 234, 200, 13),
        edit(id::KEY).at(26, 253, 526, 21).font("Courier New", -12).tab(7),
        label(id::NOTE, tr(t::NOTE))
            .transparent()
            .wrap()
            .at(26, 286, 526, 64)
            .anchors(anchor::LEFT_BOTTOM),
        button(id::BY_HAND, tr(t::BY_HAND))
            .at(26, 357, 100, 23)
            .anchors(anchor::LEFT_BOTTOM)
            .tab(8),
        // in place of OK once a try failed (Change access: Apply anyway)
        button(id::ANYWAY, tr(t::ADD_ANYWAY))
            .at(318, 357, 150, 23)
            .anchors(anchor::RIGHT_BOTTOM)
            .hidden()
            .tab(9),
        ok(id::OK, tr(t::OK)).at(389, 357, 79, 23).anchors(anchor::RIGHT_BOTTOM).tab(10),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(473, 357, 79, 23)
            .anchors(anchor::RIGHT_BOTTOM)
            .tab(11),
    ])
    .finish(fonts)
}
