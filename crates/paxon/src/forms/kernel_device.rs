//! The properties of a Linux kernel AX.25 device.

use super::dsl::{cancel, ctl, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::kernel_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "kernel_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const INTERFACE_LABEL: &str = "interface_label";
    pub const INTERFACE: &str = "interface";
    /// The call and MTU of the interface chosen, as the kernel has them.
    pub const INTERFACE_INFO: &str = "interface_info";
    pub const HINT: &str = "hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
}

/// The texts of the AX.25 page.
const AX25_TEXTS: super::shared::Ax25Texts = super::shared::Ax25Texts {
    page: t::AX25_PAGE,
    max_frame: t::MAX_FRAME_LABEL,
    rtt: t::RTT_LABEL,
    tries: t::TRIES_LABEL,
    min_outage: t::MIN_OUTAGE_LABEL,
    t2: t::T2_LABEL,
    t3: t::T3_LABEL,
    i_poll: t::I_POLL_LABEL,
    max_links: t::MAX_LINKS_LABEL,
    version: t::VERSION_LABEL,
    max_frame_ext: t::MAX_FRAME_EXT_LABEL,
    digipeat: t::DIGIPEAT,
    ui_poll: t::UI_POLL,
};

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        403,
        328 + AX25_EXTRA_HEIGHT,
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
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 289 + AX25_EXTRA_HEIGHT).tab(0).children([
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE)).children([
                label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                label(id::INTERFACE_LABEL, tr(t::INTERFACE_LABEL))
                    .transparent()
                    .focus(id::INTERFACE)
                    .at(12, 46, 355, 13),
                ctl(id::INTERFACE, Kind::ComboBox(ComboBox::default())).at(12, 62, 169, 21).tab(0),
                label(id::INTERFACE_INFO, String::new()).transparent().at(198, 66, 169, 13),
                label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 100, 355, 120),
            ]),
            super::shared::ax25_page(lang, &AX25_TEXTS),
        ]),
        ok(id::OK, tr(t::OK)).at(234, 300 + AX25_EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(318, 300 + AX25_EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
