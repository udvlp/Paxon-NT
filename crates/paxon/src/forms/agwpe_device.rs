//! The properties of an AGWPE device: the server, its radio port and the login.

use super::dsl::{cancel, ctl, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::agwpe_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "agwpe_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const HOST_LABEL: &str = "host_label";
    pub const TCP_PORT_LABEL: &str = "tcp_port_label";
    pub const RADIO_PORT_LABEL: &str = "radio_port_label";
    pub const USER_LABEL: &str = "user_label";
    pub const PASSWORD_LABEL: &str = "password_label";
    pub const HOST: &str = "host";
    pub const TCP_PORT: &str = "tcp_port";
    pub const RADIO_PORT: &str = "radio_port";
    pub const USER: &str = "user";
    pub const PASSWORD: &str = "password";
    pub const HINT: &str = "hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
    pub use crate::forms::device_name::*;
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
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE))
                .children([
                    label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                    label(id::HOST_LABEL, tr(t::HOST_LABEL))
                        .transparent()
                        .focus(id::HOST)
                        .at(12, 46, 355, 13),
                    label(id::TCP_PORT_LABEL, tr(t::TCP_PORT_LABEL))
                        .transparent()
                        .focus(id::TCP_PORT)
                        .at(12, 95, 169, 13),
                    label(id::RADIO_PORT_LABEL, tr(t::RADIO_PORT_LABEL))
                        .transparent()
                        .focus(id::RADIO_PORT)
                        .at(198, 95, 169, 13),
                    label(id::USER_LABEL, tr(t::USER_LABEL))
                        .transparent()
                        .focus(id::USER)
                        .at(12, 144, 169, 13),
                    label(id::PASSWORD_LABEL, tr(t::PASSWORD_LABEL))
                        .transparent()
                        .focus(id::PASSWORD)
                        .at(198, 144, 169, 13),
                    edit(id::HOST).at(12, 65, 355, 21).tab(0),
                    edit(id::TCP_PORT).numbers().at(12, 114, 80, 21).tab(1),
                    edit(id::RADIO_PORT).numbers().at(198, 114, 80, 21).tab(2),
                    edit(id::USER).at(12, 163, 169, 21).tab(3),
                    ctl(
                        id::PASSWORD,
                        Kind::Edit(Edit { password_char: Some('*'), ..Default::default() }),
                    )
                    .at(198, 163, 169, 21)
                    .tab(4),
                    label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 246, 355, 64),
                ])
                .children(super::shared::device_name(tr(t::NAME_LABEL), (12, 193), 355, 5)),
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
