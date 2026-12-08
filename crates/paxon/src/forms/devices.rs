//! The settings page of the devices.

use i18n::Language;
use i18n::form::devices as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "devices";
    pub const DRIVERS_GROUP: &str = "drivers_group";
    pub const PROPERTIES: &str = "properties";
    pub const ADD: &str = "add";
    pub const REMOVE: &str = "remove";
    pub const DEVICE_LIST: &str = "device_list";
    pub const DOWN: &str = "down";
    pub const UP: &str = "up";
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
        Rect::new(0, 0, 439, 277),
    );
    form.child(
        id::DRIVERS_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::DRIVERS_GROUP), ..Default::default() }),
        Rect::new(6, 6, 427, 265),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(0);
            c.tab_stop = Some(true);
            c.child(
                id::PROPERTIES,
                Kind::Button(Button { caption: tr(t::PROPERTIES), ..Default::default() }),
                Rect::new(6, 234, 79, 23),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::ADD,
                Kind::Button(Button { caption: tr(t::ADD), ..Default::default() }),
                Rect::new(90, 234, 79, 23),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::REMOVE,
                Kind::Button(Button { caption: tr(t::REMOVE), ..Default::default() }),
                Rect::new(174, 234, 79, 23),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
                    c.tab_order = Some(3);
                },
            );
            c.child(
                id::DEVICE_LIST,
                Kind::ListView(ListView {
                    columns: vec![
                        Column {
                            caption: tr(t::DEVICE_LIST_COLUMN_1),
                            width: 80,
                            ..Default::default()
                        },
                        Column {
                            caption: tr(t::DEVICE_LIST_COLUMN_2),
                            width: 126,
                            ..Default::default()
                        },
                        Column {
                            caption: tr(t::DEVICE_LIST_COLUMN_3),
                            width: 190,
                            ..Default::default()
                        },
                    ],
                    read_only: true,
                    double_click_events: true,
                    ..Default::default()
                }),
                Rect::new(6, 18, 415, 211),
                |c| {
                    c.anchors = Anchors::ALL;
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::DOWN,
                Kind::Button(Button { glyph: Some("down".into()), ..Default::default() }),
                Rect::new(290, 234, 23, 23),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
                    c.tab_order = Some(5);
                },
            );
            c.child(
                id::UP,
                Kind::Button(Button { glyph: Some("up".into()), ..Default::default() }),
                Rect::new(264, 234, 23, 23),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
                    c.tab_order = Some(4);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
