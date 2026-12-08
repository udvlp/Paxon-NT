//! The settings page of colours, font and toolbar.

use i18n::Language;
use i18n::form::display as t;
use widgets::form::{Align, Anchors};
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "display";
    pub const DISPLAY_GROUP: &str = "display_group";
    pub const FONT_SIZE_LABEL: &str = "font_size_label";
    pub const EXAMPLE_LABEL: &str = "example_label";
    pub const FONT_SIZE: &str = "font_size";
    pub const EXAMPLE_PANEL: &str = "example_panel";
    pub const EXAMPLE: &str = "example";
    pub const COLOR_PAGES: &str = "color_pages";
    pub const OUTPUT_COLORS_PAGE: &str = "output_colors_page";
    pub const OUTPUT_BACKGROUND_LABEL: &str = "output_background_label";
    pub const OUTPUT_LOCAL_LABEL: &str = "output_local_label";
    pub const OUTPUT_STATUS_LABEL: &str = "output_status_label";
    pub const OUTPUT_SENT_LABEL: &str = "output_sent_label";
    pub const OUTPUT_RECEIVED_LABEL: &str = "output_received_label";
    pub const OUTPUT_LINE: &str = "output_line";
    pub const OUTPUT_RECEIVED: &str = "output_received";
    pub const OUTPUT_DEFAULTS: &str = "output_defaults";
    pub const OUTPUT_BACKGROUND: &str = "output_background";
    pub const OUTPUT_LOCAL: &str = "output_local";
    pub const OUTPUT_STATUS: &str = "output_status";
    pub const OUTPUT_SENT: &str = "output_sent";
    pub const INPUT_COLORS_PAGE: &str = "input_colors_page";
    pub const INPUT_BACKGROUND_LABEL: &str = "input_background_label";
    pub const INPUT_NEW_LABEL: &str = "input_new_label";
    pub const INPUT_SENT_LABEL: &str = "input_sent_label";
    pub const INPUT_LINE: &str = "input_line";
    pub const INPUT_SENT: &str = "input_sent";
    pub const INPUT_NEW: &str = "input_new";
    pub const INPUT_BACKGROUND: &str = "input_background";
    pub const INPUT_DEFAULTS: &str = "input_defaults";
    pub const MONITOR_COLORS_PAGE: &str = "monitor_colors_page";
    pub const MONITOR_HEADER_RECEIVED_LABEL: &str = "monitor_header_received_label";
    pub const MONITOR_DATA_LABEL: &str = "monitor_data_label";
    pub const MONITOR_BACKGROUND_LABEL: &str = "monitor_background_label";
    pub const MONITOR_HEADER_SENT_LABEL: &str = "monitor_header_sent_label";
    pub const MONITOR_LINE: &str = "monitor_line";
    pub const MONITOR_LOCAL_LABEL: &str = "monitor_local_label";
    pub const MONITOR_DATA: &str = "monitor_data";
    pub const MONITOR_HEADER_RECEIVED: &str = "monitor_header_received";
    pub const MONITOR_HEADER_SENT: &str = "monitor_header_sent";
    pub const MONITOR_BACKGROUND: &str = "monitor_background";
    pub const MONITOR_DEFAULTS: &str = "monitor_defaults";
    pub const MONITOR_LOCAL: &str = "monitor_local";

    /// The colour buttons of the output, the input and the monitor page.
    pub const OUTPUT_COLORS: [&str; 5] =
        [OUTPUT_RECEIVED, OUTPUT_SENT, OUTPUT_STATUS, OUTPUT_LOCAL, OUTPUT_BACKGROUND];
    pub const INPUT_COLORS: [&str; 3] = [INPUT_NEW, INPUT_SENT, INPUT_BACKGROUND];
    pub const MONITOR_COLORS: [&str; 5] = [
        MONITOR_HEADER_RECEIVED,
        MONITOR_HEADER_SENT,
        MONITOR_DATA,
        MONITOR_LOCAL,
        MONITOR_BACKGROUND,
    ];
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
        Rect::new(0, 0, 443, 281),
    );
    form.child(
        id::DISPLAY_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::TITLE), ..Default::default() }),
        Rect::new(6, 6, 431, 269),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(0);
            c.child(
                id::FONT_SIZE_LABEL,
                Kind::Label(Label {
                    caption: tr(t::FONT_SIZE_LABEL),
                    transparent: true,
                    ..Default::default()
                }),
                Rect::new(6, 225, 85, 13),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
                },
            );
            c.child(
                id::EXAMPLE_LABEL,
                Kind::Label(Label {
                    caption: tr(t::EXAMPLE_LABEL),
                    transparent: true,
                    ..Default::default()
                }),
                Rect::new(222, 22, 133, 13),
                |_| {},
            );
            c.child(
                id::FONT_SIZE,
                Kind::ComboBox(ComboBox { style: ComboStyle::DropDownList, ..Default::default() }),
                Rect::new(6, 240, 205, 21),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::EXAMPLE_PANEL,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    ..Default::default()
                }),
                Rect::new(222, 37, 203, 224),
                |c| {
                    c.anchors = Anchors::ALL;
                    c.tab_order = Some(2);
                    c.child(
                        id::EXAMPLE,
                        Kind::Console(Console::default()),
                        Rect::new(0, 0, 199, 220),
                        |c| {
                            c.align = Align::Fill;
                            c.font.name = "Fixedsys".into();
                            c.tab_order = Some(0);
                        },
                    );
                },
            );
            c.child(
                id::COLOR_PAGES,
                Kind::Tabs(Tabs {
                    active_page: id::OUTPUT_COLORS_PAGE.into(),
                    ..Default::default()
                }),
                Rect::new(6, 18, 205, 205),
                |c| {
                    c.tab_order = Some(0);
                    c.child(
                        id::OUTPUT_COLORS_PAGE,
                        Kind::TabPage(TabPage {
                            caption: tr(t::OUTPUT_COLORS_PAGE),
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 0, 0),
                        |c| {
                            c.child(
                                id::OUTPUT_BACKGROUND_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_BACKGROUND_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 122, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::OUTPUT_LOCAL_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_LOCAL_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 83, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::OUTPUT_STATUS_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_STATUS_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 59, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::OUTPUT_SENT_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_SENT_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 35, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::OUTPUT_RECEIVED_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_RECEIVED_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 11, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::OUTPUT_LINE,
                                Kind::Line(Line { shape: LineShape::Top, ..Default::default() }),
                                Rect::new(2, 108, 193, 3),
                                |_| {},
                            );
                            c.child(
                                id::OUTPUT_RECEIVED,
                                Kind::ColorButton,
                                Rect::new(6, 6, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(0);
                                },
                            );
                            c.child(
                                id::OUTPUT_DEFAULTS,
                                Kind::Button(Button {
                                    caption: tr(t::OUTPUT_DEFAULTS),
                                    ..Default::default()
                                }),
                                Rect::new(90, 150, 103, 23),
                                |c| {
                                    c.tab_order = Some(5);
                                },
                            );
                            c.child(
                                id::OUTPUT_BACKGROUND,
                                Kind::ColorButton,
                                Rect::new(6, 117, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(4);
                                },
                            );
                            c.child(
                                id::OUTPUT_LOCAL,
                                Kind::ColorButton,
                                Rect::new(6, 78, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(3);
                                },
                            );
                            c.child(
                                id::OUTPUT_STATUS,
                                Kind::ColorButton,
                                Rect::new(6, 54, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(2);
                                },
                            );
                            c.child(
                                id::OUTPUT_SENT,
                                Kind::ColorButton,
                                Rect::new(6, 30, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(1);
                                },
                            );
                        },
                    );
                    c.child(
                        id::INPUT_COLORS_PAGE,
                        Kind::TabPage(TabPage {
                            caption: tr(t::INPUT_COLORS_PAGE),
                            image_index: Some(2),
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 0, 0),
                        |c| {
                            c.child(
                                id::INPUT_BACKGROUND_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_BACKGROUND_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 73, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::INPUT_NEW_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::INPUT_NEW_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 11, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::INPUT_SENT_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_SENT_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 35, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::INPUT_LINE,
                                Kind::Line(Line { shape: LineShape::Top, ..Default::default() }),
                                Rect::new(2, 60, 193, 3),
                                |_| {},
                            );
                            c.child(
                                id::INPUT_SENT,
                                Kind::ColorButton,
                                Rect::new(6, 30, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(1);
                                },
                            );
                            c.child(
                                id::INPUT_NEW,
                                Kind::ColorButton,
                                Rect::new(6, 6, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(0);
                                },
                            );
                            c.child(
                                id::INPUT_BACKGROUND,
                                Kind::ColorButton,
                                Rect::new(6, 69, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(2);
                                },
                            );
                            c.child(
                                id::INPUT_DEFAULTS,
                                Kind::Button(Button {
                                    caption: tr(t::OUTPUT_DEFAULTS),
                                    ..Default::default()
                                }),
                                Rect::new(90, 150, 103, 23),
                                |c| {
                                    c.tab_order = Some(3);
                                },
                            );
                        },
                    );
                    c.child(
                        id::MONITOR_COLORS_PAGE,
                        Kind::TabPage(TabPage {
                            caption: tr(t::MONITOR_COLORS_PAGE),
                            image_index: Some(1),
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 0, 0),
                        |c| {
                            c.child(
                                id::MONITOR_HEADER_RECEIVED_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::MONITOR_HEADER_RECEIVED_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 11, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::MONITOR_DATA_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::MONITOR_DATA_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 59, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::MONITOR_BACKGROUND_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_BACKGROUND_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 122, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::MONITOR_HEADER_SENT_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::MONITOR_HEADER_SENT_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 35, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::MONITOR_LINE,
                                Kind::Line(Line { shape: LineShape::Top, ..Default::default() }),
                                Rect::new(2, 108, 193, 3),
                                |_| {},
                            );
                            c.child(
                                id::MONITOR_LOCAL_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::OUTPUT_LOCAL_LABEL),
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(42, 83, 151, 13),
                                |_| {},
                            );
                            c.child(
                                id::MONITOR_DATA,
                                Kind::ColorButton,
                                Rect::new(6, 54, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(2);
                                },
                            );
                            c.child(
                                id::MONITOR_HEADER_RECEIVED,
                                Kind::ColorButton,
                                Rect::new(6, 6, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(0);
                                },
                            );
                            c.child(
                                id::MONITOR_HEADER_SENT,
                                Kind::ColorButton,
                                Rect::new(6, 30, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(1);
                                },
                            );
                            c.child(
                                id::MONITOR_BACKGROUND,
                                Kind::ColorButton,
                                Rect::new(6, 117, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(3);
                                },
                            );
                            c.child(
                                id::MONITOR_DEFAULTS,
                                Kind::Button(Button {
                                    caption: tr(t::OUTPUT_DEFAULTS),
                                    ..Default::default()
                                }),
                                Rect::new(90, 150, 103, 23),
                                |c| {
                                    c.tab_order = Some(4);
                                },
                            );
                            c.child(
                                id::MONITOR_LOCAL,
                                Kind::ColorButton,
                                Rect::new(6, 78, 31, 23),
                                |c| {
                                    c.color = color::WINDOW;
                                    c.tab_order = Some(5);
                                },
                            );
                        },
                    );
                },
            );
        },
    );
    form.layout(fonts);
    form
}
