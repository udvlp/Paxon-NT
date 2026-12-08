//! The settings page of the monitor.

use i18n::Language;
use i18n::form::monitor as t;
use widgets::form::{Align, Anchors};
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "monitor";
    pub const MONITOR_GROUP: &str = "monitor_group";
    pub const EXAMPLE_LABEL: &str = "example_label";
    pub const SEPARATOR: &str = "separator";
    pub const UNPROTO: &str = "unproto";
    pub const INFORMATION: &str = "information";
    pub const INFORMATION_CONTENT: &str = "information_content";
    pub const INFORMATION_BINARY: &str = "information_binary";
    pub const LOCAL: &str = "local";
    pub const STATUS: &str = "status";
    pub const EXAMPLE_PANEL: &str = "example_panel";
    pub const EXAMPLE: &str = "example";
    pub const PORT_NUMBER: &str = "port_number";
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
        Rect::new(0, 0, 435, 273),
    );
    form.child(
        id::MONITOR_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::TITLE), ..Default::default() }),
        Rect::new(6, 6, 423, 260),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(0);
            c.child(
                id::EXAMPLE_LABEL,
                Kind::Label(Label {
                    caption: tr(t::EXAMPLE_LABEL),
                    transparent: true,
                    ..Default::default()
                }),
                Rect::new(6, 120, 133, 13),
                |_| {},
            );
            c.child(
                id::SEPARATOR,
                Kind::Line(Line { shape: LineShape::Left, ..Default::default() }),
                Rect::new(211, 12, 2, 95),
                |_| {},
            );
            c.child(
                id::UNPROTO,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::UNPROTO),
                    state: CheckState::Grayed,
                    ..Default::default()
                }),
                Rect::new(6, 72, 200, 16),
                |c| {
                    c.tab_order = Some(3);
                },
            );
            c.child(
                id::INFORMATION,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::INFORMATION),
                    state: CheckState::Grayed,
                    ..Default::default()
                }),
                Rect::new(6, 18, 200, 16),
                |c| {
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::INFORMATION_CONTENT,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::INFORMATION_CONTENT),
                    state: CheckState::Grayed,
                    ..Default::default()
                }),
                Rect::new(18, 36, 169, 16),
                |c| {
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::INFORMATION_BINARY,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::INFORMATION_BINARY),
                    state: CheckState::Grayed,
                    ..Default::default()
                }),
                Rect::new(30, 54, 157, 16),
                |c| {
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::LOCAL,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::LOCAL),
                    state: CheckState::Grayed,
                    ..Default::default()
                }),
                Rect::new(216, 18, 200, 16),
                |c| {
                    c.tab_order = Some(5);
                },
            );
            c.child(
                id::STATUS,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::STATUS),
                    state: CheckState::Grayed,
                    ..Default::default()
                }),
                Rect::new(6, 90, 200, 16),
                |c| {
                    c.tab_order = Some(4);
                },
            );
            c.child(
                id::EXAMPLE_PANEL,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    ..Default::default()
                }),
                Rect::new(6, 135, 411, 118),
                |c| {
                    c.anchors = Anchors::ALL;
                    c.tab_order = Some(6);
                    c.child(
                        id::EXAMPLE,
                        Kind::Console(Console::default()),
                        Rect::new(0, 0, 407, 114),
                        |c| {
                            c.align = Align::Fill;
                            c.font.name = "Paxon Small".into();
                            c.font.height = -9;
                            c.tab_order = Some(0);
                        },
                    );
                },
            );
            c.child(
                id::PORT_NUMBER,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::PORT_NUMBER),
                    state: CheckState::Grayed,
                    ..Default::default()
                }),
                Rect::new(216, 36, 200, 16),
                |c| {
                    c.tab_order = Some(7);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
