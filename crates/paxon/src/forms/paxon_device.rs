//! The properties of the port of another Paxon, in the words of an AXUDP device.

use super::axudp_device::AX25_TEXTS;
use super::dsl::{button, cancel, combo, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::axudp_device as common;
use i18n::form::paxon_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "paxon_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const ACCESS_LABEL: &str = "access_label";
    pub const ACCESS: &str = "access";
    pub const ADDRESS_LABEL: &str = "address_label";
    pub const ADDRESS: &str = "address";
    pub const PORT_LABEL: &str = "port_label";
    pub const PORT: &str = "port";
    /// Asks the other Paxon which ports it lends.
    pub const ASK: &str = "ask";
    pub const ANSWER: &str = "answer";
    pub const HINT: &str = "hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
    pub use crate::forms::device_name::*;
}

/// The room for the second line more than an AXUDP device has.
const EXTRA_HEIGHT: i32 = AX25_EXTRA_HEIGHT + 49;

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let text =
        |name: &str, caption, target: &str| label(name, tr(caption)).transparent().focus(target);
    window(
        id::FORM,
        403,
        341 + EXTRA_HEIGHT,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons {
                minimize: false,
                maximize: false,
                help: true,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 301 + EXTRA_HEIGHT).tab(0).children([
            tab_page(id::DEVICE_PAGE, "Paxon".into()).children([
                label(id::STATUS, tr(common::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                text(id::ACCESS_LABEL, t::ACCESS_LABEL, id::ACCESS).at(12, 46, 355, 13),
                edit(id::ACCESS).at(12, 65, 355, 21).tab(0),
                text(id::ADDRESS_LABEL, t::ADDRESS_LABEL, id::ADDRESS).at(12, 95, 355, 13),
                edit(id::ADDRESS).at(12, 114, 355, 21).tab(1),
                text(id::PORT_LABEL, t::PORT_LABEL, id::PORT).at(12, 144, 355, 13),
                combo(id::PORT, ComboStyle::DropDown).at(12, 163, 260, 21).tab(2),
                button(id::ASK, tr(t::ASK)).at(278, 162, 89, 23).tab(3),
                label(id::ANSWER, String::new()).transparent().wrap().at(12, 193, 355, 32),
                text(id::NAME_LABEL, common::NAME_LABEL, id::NAME).at(12, 233, 355, 13),
                edit(id::NAME).at(12, 252, 355, 21).tab(4),
                label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 285, 355, 96),
            ]),
            super::shared::ax25_page(lang, &AX25_TEXTS),
        ]),
        ok(id::OK, tr(common::OK)).at(234, 312 + EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(common::CANCEL))
            .at(318, 312 + EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
