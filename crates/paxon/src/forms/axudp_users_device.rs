//! The properties of the user access over AXUDP, in the words of an AXUDP device.

use super::axudp_device::AX25_TEXTS;
use super::dsl::{cancel, check, ctl, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::axudp_device as common;
use i18n::form::axudp_users_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "axudp_users_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const LOCAL_PORT_LABEL: &str = "local_port_label";
    pub const LOCAL_PORT: &str = "local_port";
    pub const DIRECT: &str = "direct";
    pub const HINT: &str = "hint";
    pub const LOGIN_PAGE: &str = "login_page";
    pub const LOGIN: &str = "login";
    pub const USERS_LABEL: &str = "users_label";
    pub const USERS: &str = "users";
    pub const LOGIN_HINT: &str = "login_hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
    pub use crate::forms::device_name::*;
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    // (an entry per line)
    let list = Edit {
        multiline: true,
        scroll_bars: ScrollBars::Both,
        word_wrap: false,
        auto_select: false,
        ..Default::default()
    };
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
            tab_page(id::DEVICE_PAGE, tr(common::DEVICE_PAGE)).children([
                label(id::STATUS, tr(common::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                label(id::LOCAL_PORT_LABEL, tr(common::LOCAL_PORT_LABEL))
                    .transparent()
                    .focus(id::LOCAL_PORT)
                    .at(12, 46, 355, 13),
                label(id::NAME_LABEL, tr(common::NAME_LABEL))
                    .transparent()
                    .focus(id::NAME)
                    .at(12, 95, 355, 13),
                edit(id::LOCAL_PORT).numbers().at(12, 65, 80, 21).tab(0),
                edit(id::NAME).at(12, 114, 355, 21).tab(1),
                check(id::DIRECT, tr(t::DIRECT)).at(12, 146, 355, 17).tab(2),
                label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 175, 355, 128),
            ]),
            tab_page(id::LOGIN_PAGE, tr(t::LOGIN_PAGE)).children([
                check(id::LOGIN, tr(t::LOGIN)).at(12, 12, 355, 17).tab(0),
                label(id::USERS_LABEL, tr(t::USERS_LABEL))
                    .transparent()
                    .focus(id::USERS)
                    .at(12, 44, 355, 13),
                ctl(id::USERS, Kind::Edit(list)).at(12, 63, 355, 160).tab(1),
                label(id::LOGIN_HINT, tr(t::LOGIN_HINT)).transparent().wrap().at(12, 235, 355, 112),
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
