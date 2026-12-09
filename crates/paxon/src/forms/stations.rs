//! The station database.

use i18n::Language;
use i18n::form::stations as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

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
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            min_width: 501,
            min_height: 380,
            key_preview: true,
            ..Default::default()
        }),
        Rect::new(0, 0, 493, 353),
    );
    form.child(
        id::PAGES,
        Kind::Tabs(Tabs { active_page: id::GENERAL_PAGE.into(), ..Default::default() }),
        Rect::new(114, 30, 373, 292),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(1);
            c.tab_stop = Some(false);
            c.child(
                id::GENERAL_PAGE,
                Kind::TabPage(TabPage { caption: tr(t::GENERAL_PAGE), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::GENERAL_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::GENERAL_PAGE),
                            ..Default::default()
                        }),
                        Rect::new(6, 3, 353, 61),
                        |c| {
                            c.anchors =
                                Anchors { left: true, top: true, right: true, bottom: false };
                            c.tab_order = Some(0);
                            c.child(
                                id::NAME_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::NAME_LABEL),
                                    transparent: true,
                                    focus_control: Some(id::NAME.into()),
                                    ..Default::default()
                                }),
                                Rect::new(6, 18, 49, 13),
                                |_| {},
                            );
                            c.child(
                                id::STATION_TYPE_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::STATION_TYPE_LABEL),
                                    transparent: true,
                                    focus_control: Some(id::STATION_TYPE.into()),
                                    ..Default::default()
                                }),
                                Rect::new(244, 18, 37, 13),
                                |c| {
                                    c.anchors = Anchors {
                                        left: false,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                },
                            );
                            c.child(
                                id::STATION_TYPE,
                                Kind::ComboBox(ComboBox {
                                    style: ComboStyle::DropDownList,
                                    ..Default::default()
                                }),
                                Rect::new(244, 33, 103, 21),
                                |c| {
                                    c.anchors = Anchors {
                                        left: false,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                    c.tab_order = Some(1);
                                },
                            );
                            c.child(
                                id::NAME,
                                Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                                Rect::new(6, 33, 227, 21),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                    c.tab_order = Some(0);
                                },
                            );
                        },
                    );
                    c.child(
                        id::NOTES_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::NOTES_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(6, 72, 353, 116),
                        |c| {
                            c.anchors = Anchors::ALL;
                            c.tab_order = Some(1);
                            c.child(
                                id::NOTES,
                                Kind::Edit(Edit {
                                    multiline: true,
                                    max_length: 16384,
                                    auto_select: false,
                                    ..Default::default()
                                }),
                                Rect::new(6, 18, 341, 91),
                                |c| {
                                    c.anchors = Anchors::ALL;
                                    c.tab_order = Some(0);
                                },
                            );
                        },
                    );
                    c.child(
                        id::FIREWALL_GROUP,
                        Kind::GroupBox(GroupBox { caption: " ".into(), ..Default::default() }),
                        Rect::new(6, 196, 172, 61),
                        |c| {
                            c.anchors =
                                Anchors { left: true, top: false, right: false, bottom: true };
                            c.tab_order = Some(2);
                            c.child(
                                id::INCOMING_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::INCOMING_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(6, 18, 142, 13),
                                |_| {},
                            );
                            c.child(
                                id::INCOMING,
                                Kind::ComboBox(ComboBox {
                                    style: ComboStyle::DropDownList,
                                    ..Default::default()
                                }),
                                Rect::new(6, 33, 160, 21),
                                |c| {
                                    c.tab_order = Some(1);
                                },
                            );
                            c.child(
                                id::FIREWALL,
                                Kind::CheckBox(CheckBox {
                                    caption: tr(t::FIREWALL),
                                    ..Default::default()
                                }),
                                Rect::new(8, 0, 85, 14),
                                |c| {
                                    c.tab_order = Some(0);
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                id::PASSWORDS_PAGE,
                Kind::TabPage(TabPage { caption: tr(t::PASSWORDS_PAGE), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::PASSWORDS_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::PASSWORDS_PAGE),
                            ..Default::default()
                        }),
                        Rect::new(6, 3, 353, 254),
                        |c| {
                            c.anchors = Anchors::ALL;
                            c.tab_order = Some(0);
                            c.child(
                                id::PASSWORDS,
                                Kind::ListView(ListView {
                                    columns: vec![
                                        Column {
                                            caption: tr(t::PASSWORDS_COLUMN_1),
                                            width: 113,
                                            ..Default::default()
                                        },
                                        Column {
                                            caption: tr(t::PASSWORDS_COLUMN_2),
                                            width: 98,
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
                                Rect::new(6, 18, 343, 203),
                                |c| {
                                    c.anchors = Anchors::ALL;
                                    c.tab_order = Some(0);
                                },
                            );
                            c.child(
                                id::ADD_PASSWORD,
                                Kind::Button(Button {
                                    caption: tr(t::ADD_PASSWORD),
                                    ..Default::default()
                                }),
                                Rect::new(6, 226, 78, 23),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: false,
                                        right: false,
                                        bottom: true,
                                    };
                                    c.tab_order = Some(1);
                                },
                            );
                            c.child(
                                id::REMOVE_PASSWORD,
                                Kind::Button(Button {
                                    caption: tr(t::REMOVE_PASSWORD),
                                    ..Default::default()
                                }),
                                Rect::new(90, 226, 78, 23),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: false,
                                        right: false,
                                        bottom: true,
                                    };
                                    c.tab_order = Some(2);
                                },
                            );
                            c.child(
                                id::EDIT_PASSWORD,
                                Kind::Button(Button {
                                    // (no dialog result: the DFM's `ModalResult = 1` did
                                    // nothing in a window opened with `Show`)
                                    caption: tr(t::EDIT_PASSWORD),
                                    ..Default::default()
                                }),
                                Rect::new(174, 226, 78, 23),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: false,
                                        right: false,
                                        bottom: true,
                                    };
                                    c.tab_order = Some(3);
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                id::TEXTS_PAGE,
                Kind::TabPage(TabPage { caption: tr(t::TEXTS_PAGE), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::REMOTE_PAGE,
                Kind::TabPage(TabPage { caption: tr(t::REMOTE_PAGE), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::SOUNDS_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::SOUNDS_PAGE),
                    image_index: Some(4),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
        },
    );
    form.child(
        id::CLOSE,
        Kind::Button(Button { caption: tr(t::CLOSE), cancel: true, ..Default::default() }),
        Rect::new(408, 327, 79, 23),
        |c| {
            c.anchors = Anchors { left: false, top: false, right: true, bottom: true };
            c.tab_order = Some(4);
        },
    );
    form.child(
        id::ADD_CALLSIGN,
        Kind::Button(Button { caption: tr(t::ADD_CALLSIGN), ..Default::default() }),
        Rect::new(6, 327, 49, 23),
        |c| {
            c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
            c.tab_order = Some(2);
            c.tab_stop = Some(false);
        },
    );
    form.child(
        id::REMOVE_CALLSIGN,
        Kind::Button(Button { caption: tr(t::REMOVE_CALLSIGN), ..Default::default() }),
        Rect::new(60, 327, 49, 23),
        |c| {
            c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
            c.tab_order = Some(3);
            c.tab_stop = Some(false);
        },
    );
    form.child(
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
        Rect::new(6, 6, 103, 316),
        |c| {
            c.anchors = Anchors { left: true, top: true, right: false, bottom: true };
            c.tab_order = Some(0);
        },
    );
    form.child(
        id::HEADER_PANEL,
        Kind::Panel(Panel {
            outer_edge: Edge::Sunken,
            inner_edge: Edge::Raised,
            ..Default::default()
        }),
        Rect::new(114, 6, 373, 20),
        |c| {
            c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
            c.tab_order = Some(5);
            c.child(
                id::HEADER,
                Kind::Label(Label { caption: "·".into(), ..Default::default() }),
                Rect::new(6, 3, 358, 13),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                },
            );
        },
    );
    form.layout(fonts);
    form
}
