//! The core switcher, Reachable from other computers. Access: this computer only or in the
//! local network (with how others reach it there; the address itself under More), the relay
//! it is reached through from outside (with what the relay sees, and a link to the privacy
//! policy of the public relay; another relay under More), and the computers the core lets
//! in, with when they connected last (allowed and blocked here, on the core's own computer).
//! Running without a
//! window: one choice how Paxon runs (with the window, on after it, as the user's service, as
//! the computer's service), how it runs now and what the choice means; and stopped.

use super::dsl::{B, button, cancel, check, ctl, edit, label, ok, radio, tab_page, tabs, window};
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
    pub const ONLY_HERE: &str = "only_here";
    pub const NETWORK: &str = "network";
    /// The address for other computers (under More).
    pub const LISTEN: &str = "listen";
    /// How other computers reach this one in the network.
    pub const REACH: &str = "reach";
    pub const MORE: &str = "more";
    pub const RELAY: &str = "relay";
    pub const RELAY_URL: &str = "relay_url";
    pub const RELAY_NOTE: &str = "relay_note";
    pub const RELAY_STATE: &str = "relay_state";
    pub const RELAY_PRIVACY: &str = "relay_privacy";
    pub const CLIENTS_LABEL: &str = "clients_label";
    pub const CLIENTS: &str = "clients";
    /// Allow a computer (its access line in a window of its own).
    pub const ALLOW: &str = "allow";
    pub const REMOVE: &str = "remove";
    pub const NOTE: &str = "note";
    /// "Paxon runs on this computer …", the head of the four choices.
    pub const RUN_HEAD: &str = "run_head";
    /// Only while a window is open.
    pub const RUN_WINDOW: &str = "run_window";
    /// On after the window, until the logout.
    pub const RUN_BACKGROUND: &str = "run_background";
    /// From the login, as the user's service.
    pub const RUN_USER: &str = "run_user";
    /// From the computer's start, as its service.
    pub const RUN_SYSTEM: &str = "run_system";
    /// How it runs now, as the core tells it.
    pub const RUN_NOW: &str = "run_now";
    /// What the chosen way means.
    pub const RUN_NOTE: &str = "run_note";
    pub const MORE_WINDOWS: &str = "more_windows";
    pub const STOP: &str = "stop";
    pub const STOP_NOTE: &str = "stop_note";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const APPLY: &str = "apply";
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
        ok(id::OK, tr(t::OK)).at(245, 471, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(329, 471, 79, 23).tab(2),
        button(id::APPLY, tr(t::APPLY)).at(413, 471, 79, 23).tab(3),
    ])
    .finish(fonts)
}

/// The page Access.
fn access(lang: Language) -> Vec<B> {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let column =
        |caption: i18n::Id, width| Column { caption: tr(caption), width, ..Default::default() };
    vec![
        radio(id::ONLY_HERE, tr(t::ONLY_HERE)).at(8, 10, 300, 17).tab(0),
        radio(id::NETWORK, tr(t::NETWORK)).at(8, 33, 184, 17).tab(1),
        // under More
        edit(id::LISTEN).at(196, 31, 180, 21).hidden().tab(2),
        button(id::MORE, tr(t::MORE)).at(392, 8, 80, 23).tab(3),
        label(id::REACH, String::new()).transparent().wrap().at(24, 54, 448, 26),
        check(id::RELAY, tr(t::RELAY)).at(8, 86, 184, 17).tab(4),
        // under More
        edit(id::RELAY_URL).at(196, 84, 276, 21).hidden().tab(5),
        label(id::RELAY_NOTE, tr(t::RELAY_NOTE)).transparent().wrap().at(24, 108, 448, 32),
        label(id::RELAY_STATE, String::new()).transparent().at(24, 142, 448, 13),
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
        .at(24, 158, 300, 13)
        .font_color(LINK_COLOR)
        .cursor(Cursor::Hand),
        label(id::CLIENTS_LABEL, tr(t::CLIENTS_LABEL))
            .transparent()
            .focus(id::CLIENTS)
            .at(8, 178, 464, 13),
        ctl(
            id::CLIENTS,
            Kind::ListView(ListView {
                columns: vec![
                    column(t::CLIENTS_COLUMN_1, 180),
                    column(t::CLIENTS_COLUMN_2, 160),
                    column(t::CLIENTS_COLUMN_3, 100),
                ],
                row_select: true,
                read_only: true,
                ..Default::default()
            }),
        )
        .at(8, 197, 464, 128)
        .tab(6),
        button(id::ALLOW, tr(t::ALLOW)).at(8, 333, 150, 23).tab(7),
        button(id::REMOVE, tr(t::REMOVE)).at(166, 333, 100, 23).tab(8),
        label(id::NOTE, tr(t::NOTE)).transparent().wrap().at(8, 364, 464, 48),
    ]
}

/// The page Running without a window.
fn background(lang: Language) -> Vec<B> {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    vec![
        // (the program names the core on another computer)
        label(id::RUN_HEAD, tr(t::RUN_HEAD)).transparent().at(8, 10, 464, 13),
        radio(id::RUN_WINDOW, tr(t::RUN_WINDOW)).at(16, 30, 456, 17).tab(0),
        radio(id::RUN_BACKGROUND, tr(t::RUN_BACKGROUND)).at(16, 52, 456, 17).tab(1),
        radio(id::RUN_USER, tr(t::RUN_USER)).at(16, 74, 456, 17).tab(2),
        radio(id::RUN_SYSTEM, tr(t::RUN_SYSTEM)).at(16, 96, 456, 17).tab(3),
        // (filled by the program)
        label(id::RUN_NOW, String::new()).transparent().at(8, 124, 464, 13),
        label(id::RUN_NOTE, String::new()).transparent().wrap().at(8, 145, 464, 80),
        check(id::MORE_WINDOWS, tr(t::MORE_WINDOWS)).at(8, 235, 464, 17).tab(4),
        button(id::STOP, tr(t::STOP)).at(8, 268, 160, 23).tab(5),
        label(id::STOP_NOTE, tr(t::STOP_NOTE)).transparent().wrap().at(176, 268, 296, 32),
    ]
}
