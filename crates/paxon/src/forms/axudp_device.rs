//! The properties of an AXUDP device.

use super::dsl::{cancel, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::axudp_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "axudp_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const HOST_LABEL: &str = "host_label";
    pub const REMOTE_PORT_LABEL: &str = "remote_port_label";
    pub const LOCAL_PORT_LABEL: &str = "local_port_label";
    pub const KEEPALIVE_LABEL: &str = "keepalive_label";
    pub const NAME_LABEL: &str = "name_label";
    pub const HOST: &str = "host";
    pub const REMOTE_PORT: &str = "remote_port";
    pub const LOCAL_PORT: &str = "local_port";
    pub const KEEPALIVE: &str = "keepalive";
    pub const NAME: &str = "name";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
}

/// The texts of the AX.25 page, for the AXIP device too.
pub(super) const AX25_TEXTS: super::shared::Ax25Texts = super::shared::Ax25Texts {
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
                label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                label(id::HOST_LABEL, tr(t::HOST_LABEL))
                    .transparent()
                    .focus(id::HOST)
                    .at(12, 46, 355, 13),
                label(id::REMOTE_PORT_LABEL, tr(t::REMOTE_PORT_LABEL))
                    .transparent()
                    .focus(id::REMOTE_PORT)
                    .at(12, 95, 169, 13),
                label(id::LOCAL_PORT_LABEL, tr(t::LOCAL_PORT_LABEL))
                    .transparent()
                    .focus(id::LOCAL_PORT)
                    .at(198, 95, 169, 13),
                label(id::KEEPALIVE_LABEL, tr(t::KEEPALIVE_LABEL))
                    .transparent()
                    .focus(id::KEEPALIVE)
                    .at(12, 144, 355, 13),
                label(id::NAME_LABEL, tr(t::NAME_LABEL))
                    .transparent()
                    .focus(id::NAME)
                    .at(12, 193, 355, 13),
                edit(id::HOST).at(12, 65, 355, 21).tab(0),
                edit(id::REMOTE_PORT).numbers().at(12, 114, 80, 21).tab(1),
                edit(id::LOCAL_PORT).numbers().at(198, 114, 80, 21).tab(2),
                edit(id::KEEPALIVE).numbers().at(12, 163, 80, 21).tab(3),
                edit(id::NAME).at(12, 212, 355, 21).tab(4),
            ]),
            super::shared::ax25_page(lang, &AX25_TEXTS),
        ]),
        ok(id::OK, tr(t::OK)).at(234, 312 + AX25_EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(318, 312 + AX25_EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
