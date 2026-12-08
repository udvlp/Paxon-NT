//! The general settings page.

use i18n::Language;
use i18n::form::general as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "general";
    pub const CALLSIGNS_GROUP: &str = "callsigns_group";
    pub const CALLSIGNS: &str = "callsigns";
    pub const EDIT_CALLSIGN: &str = "edit_callsign";
    pub const ADD_CALLSIGN: &str = "add_callsign";
    pub const REMOVE_CALLSIGN: &str = "remove_callsign";
    pub const IO_GROUP: &str = "io_group";
    pub const CHANNELS_LABEL: &str = "channels_label";
    pub const LINES_LABEL: &str = "lines_label";
    pub const CHANNELS_UPDOWN: &str = "channels_updown";
    pub const CHANNELS: &str = "channels";
    pub const LINES: &str = "lines";
    pub const LINES_UPDOWN: &str = "lines_updown";
    pub const LOCAL_ECHO: &str = "local_echo";
    pub const FIREWALL_GROUP: &str = "firewall_group";
    pub const INCOMING_LABEL: &str = "incoming_label";
    pub const INCOMING: &str = "incoming";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            border: Border::ToolWindow,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            ..Default::default()
        }),
        Rect::new(0, 0, 445, 268),
    );
    form.child(
        id::CALLSIGNS_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::CALLSIGNS_GROUP), ..Default::default() }),
        Rect::new(6, 6, 259, 130),
        |c| {
            c.tab_order = Some(0);
            c.child(
                id::CALLSIGNS,
                Kind::ListView(ListView {
                    columns: vec![
                        Column {
                            caption: tr(t::CALLSIGNS_COLUMN_1),
                            width: 70,
                            ..Default::default()
                        },
                        Column {
                            caption: tr(t::CALLSIGNS_COLUMN_2),
                            width: 151,
                            ..Default::default()
                        },
                    ],
                    read_only: true,
                    double_click_events: true,
                    ..Default::default()
                }),
                Rect::new(6, 18, 247, 76),
                |c| {
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::EDIT_CALLSIGN,
                Kind::Button(Button { caption: tr(t::EDIT_CALLSIGN), ..Default::default() }),
                Rect::new(6, 99, 78, 23),
                |c| {
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::ADD_CALLSIGN,
                Kind::Button(Button { caption: tr(t::ADD_CALLSIGN), ..Default::default() }),
                Rect::new(90, 99, 78, 23),
                |c| {
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::REMOVE_CALLSIGN,
                Kind::Button(Button { caption: tr(t::REMOVE_CALLSIGN), ..Default::default() }),
                Rect::new(174, 99, 78, 23),
                |c| {
                    c.tab_order = Some(3);
                },
            );
        },
    );
    form.child(
        id::IO_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::IO_GROUP), ..Default::default() }),
        Rect::new(276, 6, 163, 88),
        |c| {
            c.tab_order = Some(1);
            c.child(
                id::CHANNELS_LABEL,
                Kind::Label(Label {
                    caption: tr(t::CHANNELS_LABEL),
                    transparent: true,
                    ..Default::default()
                }),
                Rect::new(6, 18, 60, 13),
                |_| {},
            );
            c.child(
                id::LINES_LABEL,
                Kind::Label(Label {
                    caption: tr(t::LINES_LABEL),
                    transparent: true,
                    ..Default::default()
                }),
                Rect::new(84, 18, 60, 13),
                |_| {},
            );
            c.child(
                id::CHANNELS_UPDOWN,
                Kind::UpDown(UpDown {
                    buddy: Some(id::CHANNELS.into()),
                    min: 1,
                    max: 40,
                    position: 1,
                    thousands: false,
                    ..Default::default()
                }),
                Rect::new(47, 33, 13, 21),
                |c| {
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::CHANNELS,
                Kind::Edit(Edit {
                    text: "1".into(),
                    word_wrap: false,
                    max_length: 2,
                    ..Default::default()
                }),
                Rect::new(6, 33, 41, 21),
                |c| {
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::LINES,
                Kind::Edit(Edit {
                    text: "500".into(),
                    word_wrap: false,
                    max_length: 5,
                    ..Default::default()
                }),
                Rect::new(84, 33, 59, 21),
                |c| {
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::LINES_UPDOWN,
                Kind::UpDown(UpDown {
                    buddy: Some(id::LINES.into()),
                    min: 500,
                    max: 30000,
                    position: 500,
                    increment: 50,
                    thousands: false,
                }),
                Rect::new(143, 33, 12, 21),
                |c| {
                    c.tab_order = Some(3);
                },
            );
            c.child(
                id::LOCAL_ECHO,
                Kind::CheckBox(CheckBox { caption: tr(t::LOCAL_ECHO), ..Default::default() }),
                Rect::new(6, 63, 97, 18),
                |c| {
                    c.tab_order = Some(4);
                },
            );
        },
    );
    form.child(
        id::FIREWALL_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::FIREWALL_GROUP), ..Default::default() }),
        Rect::new(276, 102, 163, 61),
        |c| {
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
                Kind::ComboBox(ComboBox { style: ComboStyle::DropDownList, ..Default::default() }),
                Rect::new(6, 33, 151, 21),
                |c| {
                    c.tab_order = Some(0);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
