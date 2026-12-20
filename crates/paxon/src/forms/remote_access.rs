//! The core switcher, Reachable from other computers: the address at which other computers
//! reach the core, the relay it is reached through from outside (with what the relay sees), and the keys of the clients the
//! core lets in (made and taken back here, on the core's own computer).

use super::dsl::{button, cancel, check, ctl, edit, label, ok, window};
use i18n::Language;
use i18n::form::remote_access as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "remote_access";
    pub const LISTEN_LABEL: &str = "listen_label";
    pub const LISTEN: &str = "listen";
    pub const LISTEN_NOTE: &str = "listen_note";
    pub const RELAY: &str = "relay";
    pub const RELAY_URL: &str = "relay_url";
    pub const RELAY_NOTE: &str = "relay_note";
    pub const RELAY_STATE: &str = "relay_state";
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
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let column =
        |caption: i18n::Id, width| Column { caption: tr(caption), width, ..Default::default() };
    window(
        id::FORM,
        480,
        417,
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
        label(id::LISTEN_LABEL, tr(t::LISTEN_LABEL))
            .transparent()
            .focus(id::LISTEN)
            .at(8, 10, 464, 13),
        edit(id::LISTEN).at(8, 25, 180, 21).tab(0),
        label(id::LISTEN_NOTE, tr(t::LISTEN_NOTE)).transparent().wrap().at(196, 23, 276, 32),
        check(id::RELAY, tr(t::RELAY)).at(8, 62, 184, 17).tab(1),
        edit(id::RELAY_URL).at(196, 60, 276, 21).tab(2),
        label(id::RELAY_NOTE, tr(t::RELAY_NOTE)).transparent().wrap().at(8, 86, 464, 32),
        label(id::RELAY_STATE, String::new()).transparent().at(8, 120, 464, 13),
        label(id::CLIENTS_LABEL, tr(t::CLIENTS_LABEL))
            .transparent()
            .focus(id::CLIENTS)
            .at(8, 140, 464, 13),
        ctl(
            id::CLIENTS,
            Kind::ListView(ListView {
                columns: vec![column(t::CLIENTS_COLUMN_1, 300), column(t::CLIENTS_COLUMN_2, 140)],
                row_select: true,
                read_only: true,
                ..Default::default()
            }),
        )
        .at(8, 155, 464, 100)
        .tab(3),
        label(id::NAME_LABEL, tr(t::NAME_LABEL)).transparent().focus(id::NAME).at(8, 264, 220, 13),
        edit(id::NAME).at(8, 279, 220, 21).tab(4),
        button(id::ADD, tr(t::ADD)).at(236, 278, 116, 23).tab(5),
        button(id::REMOVE, tr(t::REMOVE)).at(356, 278, 116, 23).tab(6),
        label(id::KEY_LABEL, tr(t::KEY_LABEL)).transparent().focus(id::KEY).at(8, 308, 464, 13),
        ctl(id::KEY, Kind::Edit(Edit { read_only: true, word_wrap: false, ..Default::default() }))
            .at(8, 323, 360, 21)
            .font("Courier New", -12)
            .tab(7),
        button(id::QR, tr(t::QR)).at(372, 322, 100, 23).tab(8),
        label(id::NOTE, tr(t::NOTE)).transparent().wrap().at(8, 349, 464, 32),
        ok(id::OK, tr(t::OK)).at(309, 386, 79, 23).tab(9),
        cancel(id::CANCEL, tr(t::CANCEL)).at(393, 386, 79, 23).tab(10),
    ])
    .finish(fonts)
}
