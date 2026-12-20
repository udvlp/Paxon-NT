//! The core switcher, Reachable from other computers. Access: the address at which other
//! computers reach the core, the relay it is reached through from outside (with what the relay
//! sees, and a link to the privacy policy of the public relay), and the keys of the clients the
//! core lets in (made and taken back here, on the core's own computer). Running without a
//! window: the core in the background after the window, as a service, and stopped.

use super::dsl::{B, button, cancel, check, ctl, edit, label, ok, tab_page, tabs, window};
use i18n::Language;
use i18n::form::remote_access as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb};

/// The colour of links (Windows' `COLOR_HOTLIGHT`).
const LINK_COLOR: Rgb = Rgb::new(0x00, 0x66, 0xCC);

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "remote_access";
    pub const PAGES: &str = "pages";
    pub const ACCESS_PAGE: &str = "access_page";
    pub const BACKGROUND_PAGE: &str = "background_page";
    pub const LISTEN_LABEL: &str = "listen_label";
    pub const LISTEN: &str = "listen";
    pub const LISTEN_NOTE: &str = "listen_note";
    pub const RELAY: &str = "relay";
    pub const RELAY_URL: &str = "relay_url";
    pub const RELAY_NOTE: &str = "relay_note";
    pub const RELAY_STATE: &str = "relay_state";
    pub const RELAY_PRIVACY: &str = "relay_privacy";
    pub const CLIENTS_LABEL: &str = "clients_label";
    pub const CLIENTS: &str = "clients";
    pub const NAME_LABEL: &str = "name_label";
    pub const NAME: &str = "name";
    pub const ADD: &str = "add";
    pub const REMOVE: &str = "remove";
    pub const KEY_LABEL: &str = "key_label";
    pub const KEY: &str = "key";
    pub const QR: &str = "qr";
    pub const NOTE: &str = "note";
    pub const BACKGROUND_NOTE: &str = "background_note";
    pub const KEEP_RUNNING: &str = "keep_running";
    pub const MORE_WINDOWS: &str = "more_windows";
    pub const SERVICE: &str = "service";
    pub const SERVICE_NOTE: &str = "service_note";
    pub const STOP: &str = "stop";
    pub const STOP_NOTE: &str = "stop_note";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        498,
        502,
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
        tabs(id::PAGES, id::ACCESS_PAGE).at(6, 6, 486, 458).tab(0).children([
            tab_page(id::ACCESS_PAGE, tr(t::ACCESS_PAGE)).children(access(lang)),
            tab_page(id::BACKGROUND_PAGE, tr(t::BACKGROUND_PAGE)).children(background(lang)),
        ]),
        ok(id::OK, tr(t::OK)).at(329, 471, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(413, 471, 79, 23).tab(2),
    ])
    .finish(fonts)
}

/// The page Access.
fn access(lang: Language) -> Vec<B> {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let column =
        |caption: i18n::Id, width| Column { caption: tr(caption), width, ..Default::default() };
    vec![
        label(id::LISTEN_LABEL, tr(t::LISTEN_LABEL))
            .transparent()
            .focus(id::LISTEN)
            .at(8, 10, 464, 13),
        edit(id::LISTEN).at(8, 29, 180, 21).tab(0),
        label(id::LISTEN_NOTE, tr(t::LISTEN_NOTE)).transparent().wrap().at(196, 29, 276, 48),
        check(id::RELAY, tr(t::RELAY)).at(8, 84, 184, 17).tab(1),
        edit(id::RELAY_URL).at(196, 82, 276, 21).tab(2),
        label(id::RELAY_NOTE, tr(t::RELAY_NOTE)).transparent().wrap().at(8, 108, 464, 32),
        label(id::RELAY_STATE, String::new()).transparent().at(8, 142, 464, 13),
        // shown while the public relay is chosen (`remote_dlg`)
        ctl(
            id::RELAY_PRIVACY,
            Kind::Label(Label {
                caption: tr(t::RELAY_PRIVACY),
                transparent: true,
                accel: false,
                clickable: true,
                ..Default::default()
            }),
        )
        .at(8, 158, 300, 13)
        .font_color(LINK_COLOR)
        .cursor(Cursor::Hand),
        label(id::CLIENTS_LABEL, tr(t::CLIENTS_LABEL))
            .transparent()
            .focus(id::CLIENTS)
            .at(8, 178, 464, 13),
        ctl(
            id::CLIENTS,
            Kind::ListView(ListView {
                columns: vec![column(t::CLIENTS_COLUMN_1, 300), column(t::CLIENTS_COLUMN_2, 140)],
                row_select: true,
                read_only: true,
                ..Default::default()
            }),
        )
        .at(8, 197, 464, 84)
        .tab(3),
        label(id::NAME_LABEL, tr(t::NAME_LABEL)).transparent().focus(id::NAME).at(8, 290, 220, 13),
        edit(id::NAME).at(8, 309, 220, 21).tab(4),
        button(id::ADD, tr(t::ADD)).at(236, 308, 116, 23).tab(5),
        button(id::REMOVE, tr(t::REMOVE)).at(356, 308, 116, 23).tab(6),
        label(id::KEY_LABEL, tr(t::KEY_LABEL)).transparent().focus(id::KEY).at(8, 338, 464, 13),
        ctl(id::KEY, Kind::Edit(Edit { read_only: true, word_wrap: false, ..Default::default() }))
            .at(8, 357, 360, 21)
            .font("Courier New", -12)
            .tab(7),
        button(id::QR, tr(t::QR)).at(372, 356, 100, 23).tab(8),
        label(id::NOTE, tr(t::NOTE)).transparent().wrap().at(8, 383, 464, 32),
    ]
}

/// The page Running without a window.
fn background(lang: Language) -> Vec<B> {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    vec![
        label(id::BACKGROUND_NOTE, tr(t::BACKGROUND_NOTE)).transparent().wrap().at(8, 10, 464, 32),
        check(id::KEEP_RUNNING, tr(t::KEEP_RUNNING)).at(8, 50, 464, 17).tab(0),
        check(id::MORE_WINDOWS, tr(t::MORE_WINDOWS)).at(8, 72, 464, 17).tab(1),
        button(id::SERVICE, tr(t::SERVICE)).at(8, 104, 160, 23).tab(2),
        label(id::SERVICE_NOTE, tr(t::SERVICE_NOTE)).transparent().wrap().at(176, 104, 296, 32),
        button(id::STOP, tr(t::STOP)).at(8, 144, 160, 23).tab(3),
        label(id::STOP_NOTE, tr(t::STOP_NOTE)).transparent().wrap().at(176, 144, 296, 32),
    ]
}
