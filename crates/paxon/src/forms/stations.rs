//! The station database.

use super::dsl::{
    anchor, button, check, combo, ctl, edit, group, label, panel, tab_page, tabs, window,
};
use i18n::Language;
use i18n::form::stations as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "stations";
    pub const PAGES: &str = "pages";
    pub const GENERAL_PAGE: &str = "general_page";
    pub const GENERAL_GROUP: &str = "general_group";
    pub const NAME_LABEL: &str = "name_label";
    pub const STATION_TYPE_LABEL: &str = "station_type_label";
    pub const STATION_TYPE: &str = "station_type";
    pub const NAME: &str = "name";
    pub const NOTES_GROUP: &str = "notes_group";
    pub const NOTES: &str = "notes";
    pub const FIREWALL_GROUP: &str = "firewall_group";
    pub const INCOMING_LABEL: &str = "incoming_label";
    pub const INCOMING: &str = "incoming";
    pub const FIREWALL: &str = "firewall";
    pub const PASSWORDS_PAGE: &str = "passwords_page";
    pub const PASSWORDS_GROUP: &str = "passwords_group";
    pub const PASSWORDS: &str = "passwords";
    pub const ADD_PASSWORD: &str = "add_password";
    pub const REMOVE_PASSWORD: &str = "remove_password";
    pub const EDIT_PASSWORD: &str = "edit_password";
    pub const TEXTS_PAGE: &str = "texts_page";
    pub const REMOTE_PAGE: &str = "remote_page";
    pub const SOUNDS_PAGE: &str = "sounds_page";
    pub const CLOSE: &str = "close";
    pub const ADD_CALLSIGN: &str = "add_callsign";
    pub const REMOVE_CALLSIGN: &str = "remove_callsign";
    pub const CALLSIGNS: &str = "callsigns";
    pub const HEADER_PANEL: &str = "header_panel";
    pub const HEADER: &str = "header";
    pub const STATION_TYPE_IMAGES: &str = "station_type_images";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        493,
        353,
        Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            min_width: 501,
            min_height: 380,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        tabs(id::PAGES, id::GENERAL_PAGE)
            .at(114, 30, 373, 292)
            .anchors(Anchors::ALL)
            .tab(1)
            .no_tab_stop()
            .children([
                tab_page(id::GENERAL_PAGE, tr(t::GENERAL_PAGE)).children([
                    group(id::GENERAL_GROUP, tr(t::GENERAL_PAGE))
                        .at(6, 3, 353, 61)
                        .anchors(anchor::LEFT_TOP_RIGHT)
                        .tab(0)
                        .children([
                            label(id::NAME_LABEL, tr(t::NAME_LABEL))
                                .transparent()
                                .focus(id::NAME)
                                .at(6, 18, 49, 13),
                            label(id::STATION_TYPE_LABEL, tr(t::STATION_TYPE_LABEL))
                                .transparent()
                                .focus(id::STATION_TYPE)
                                .at(244, 18, 37, 13)
                                .anchors(anchor::TOP_RIGHT),
                            combo(id::STATION_TYPE, ComboStyle::DropDownList)
                                .at(244, 33, 103, 21)
                                .anchors(anchor::TOP_RIGHT)
                                .tab(1),
                            edit(id::NAME)
                                .at(6, 33, 227, 21)
                                .anchors(anchor::LEFT_TOP_RIGHT)
                                .tab(0),
                        ]),
                    group(id::NOTES_GROUP, tr(t::NOTES_GROUP))
                        .at(6, 72, 353, 116)
                        .anchors(Anchors::ALL)
                        .tab(1)
                        .children([ctl(
                            id::NOTES,
                            Kind::Edit(Edit {
                                multiline: true,
                                max_length: 16384,
                                auto_select: false,
                                ..Default::default()
                            }),
                        )
                        .at(6, 18, 341, 91)
                        .anchors(Anchors::ALL)
                        .tab(0)]),
                    group(id::FIREWALL_GROUP, " ".into())
                        .at(6, 196, 172, 61)
                        .anchors(anchor::LEFT_BOTTOM)
                        .tab(2)
                        .children([
                            label(id::INCOMING_LABEL, tr(t::INCOMING_LABEL))
                                .transparent()
                                .at(6, 18, 160, 13),
                            combo(id::INCOMING, ComboStyle::DropDownList).at(6, 33, 160, 21).tab(1),
                            check(id::FIREWALL, tr(t::FIREWALL)).at(8, 0, 85, 14).tab(0),
                        ]),
                ]),
                tab_page(id::PASSWORDS_PAGE, tr(t::PASSWORDS_PAGE)).children([group(
                    id::PASSWORDS_GROUP,
                    tr(t::PASSWORDS_PAGE),
                )
                .at(6, 3, 353, 254)
                .anchors(Anchors::ALL)
                .tab(0)
                .children([
                    ctl(
                        id::PASSWORDS,
                        Kind::ListView(ListView {
                            columns: vec![
                                Column {
                                    caption: tr(t::PASSWORDS_COLUMN_1),
                                    width: 119,
                                    ..Default::default()
                                },
                                Column {
                                    caption: tr(t::PASSWORDS_COLUMN_2),
                                    width: 104,
                                    ..Default::default()
                                },
                                Column {
                                    caption: tr(t::PASSWORDS_COLUMN_3),
                                    width: 98,
                                    ..Default::default()
                                },
                            ],
                            row_select: true,
                            read_only: true,
                            hide_selection: false,
                            double_click_events: true,
                            ..Default::default()
                        }),
                    )
                    .at(6, 18, 343, 203)
                    .anchors(Anchors::ALL)
                    .tab(0),
                    button(id::ADD_PASSWORD, tr(t::ADD_PASSWORD))
                        .at(6, 226, 78, 23)
                        .anchors(anchor::LEFT_BOTTOM)
                        .tab(1),
                    button(id::REMOVE_PASSWORD, tr(t::REMOVE_PASSWORD))
                        .at(90, 226, 78, 23)
                        .anchors(anchor::LEFT_BOTTOM)
                        .tab(2),
                    ctl(
                        id::EDIT_PASSWORD,
                        Kind::Button(Button {
                            // (no dialog result: the DFM's `ModalResult = 1` did
                            // nothing in a window opened with `Show`)
                            caption: tr(t::EDIT_PASSWORD),
                            ..Default::default()
                        }),
                    )
                    .at(174, 226, 78, 23)
                    .anchors(anchor::LEFT_BOTTOM)
                    .tab(3),
                ])]),
                tab_page(id::TEXTS_PAGE, tr(t::TEXTS_PAGE)),
                tab_page(id::REMOTE_PAGE, tr(t::REMOTE_PAGE)),
                tab_page(id::SOUNDS_PAGE, tr(t::SOUNDS_PAGE)).image(4),
            ]),
        ctl(
            id::CLOSE,
            Kind::Button(Button { caption: tr(t::CLOSE), cancel: true, ..Default::default() }),
        )
        .at(408, 327, 79, 23)
        .anchors(anchor::RIGHT_BOTTOM)
        .tab(4),
        button(id::ADD_CALLSIGN, tr(t::ADD_CALLSIGN))
            .at(6, 327, 49, 23)
            .anchors(anchor::LEFT_BOTTOM)
            .tab(2)
            .no_tab_stop(),
        button(id::REMOVE_CALLSIGN, tr(t::REMOVE_CALLSIGN))
            .at(60, 327, 49, 23)
            .anchors(anchor::LEFT_BOTTOM)
            .tab(3)
            .no_tab_stop(),
        ctl(
            id::CALLSIGNS,
            Kind::ListView(ListView {
                columns: vec![Column {
                    caption: tr(t::CALLSIGNS_COLUMN_1),
                    width: 75,
                    ..Default::default()
                }],
                show_headers: false,
                read_only: true,
                hide_selection: false,
                column_click: false,
                small_images: Some(id::STATION_TYPE_IMAGES.into()),
                ..Default::default()
            }),
        )
        .at(6, 6, 103, 316)
        .anchors(anchor::LEFT_TOP_BOTTOM)
        .tab(0),
        panel(id::HEADER_PANEL, Edge::Sunken)
            .inner(Edge::Raised)
            .at(114, 6, 373, 20)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(5)
            .children([label(id::HEADER, "·".into())
                .at(6, 3, 358, 13)
                .anchors(anchor::LEFT_TOP_RIGHT)]),
    ])
    .finish(fonts)
}
