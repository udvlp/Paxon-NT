//! The properties of an AXIP device: those of an AXUDP device without the ports, in its words.

use super::axudp_device::AX25_TEXTS;
use super::dsl::{cancel, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::axip_device as t;
use i18n::form::axudp_device as common;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "axip_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const HOST_LABEL: &str = "host_label";
    pub const KEEPALIVE_LABEL: &str = "keepalive_label";
    pub const NAME_LABEL: &str = "name_label";
    pub const HOST: &str = "host";
    pub const KEEPALIVE: &str = "keepalive";
    pub const NAME: &str = "name";
    pub const HINT: &str = "hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        403,
        341 + AX25_EXTRA_HEIGHT,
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
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 301 + AX25_EXTRA_HEIGHT).tab(0).children([
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE)).children([
                label(id::STATUS, tr(common::STATUS)).transparent().wrap().at(12, 12, 355, 42),
                label(id::HOST_LABEL, tr(common::HOST_LABEL))
                    .transparent()
                    .focus(id::HOST)
                    .at(12, 62, 355, 13),
                label(id::KEEPALIVE_LABEL, tr(common::KEEPALIVE_LABEL))
                    .transparent()
                    .focus(id::KEEPALIVE)
                    .at(12, 111, 355, 13),
                label(id::NAME_LABEL, tr(common::NAME_LABEL))
                    .transparent()
                    .focus(id::NAME)
                    .at(12, 160, 355, 13),
                edit(id::HOST).at(12, 81, 355, 21).tab(0),
                edit(id::KEEPALIVE).numbers().at(12, 130, 80, 21).tab(1),
                edit(id::NAME).at(12, 179, 355, 21).tab(2),
                label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 213, 355, 96),
            ]),
            super::shared::ax25_page(lang, &AX25_TEXTS),
        ]),
        ok(id::OK, tr(common::OK)).at(234, 312 + AX25_EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(common::CANCEL))
            .at(318, 312 + AX25_EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
