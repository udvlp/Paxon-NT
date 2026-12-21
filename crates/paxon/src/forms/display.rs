//! The settings page of colours, font and toolbar.

use super::dsl::{anchor, button, check, combo, ctl, group, label, line, tab_page, tabs, window};
use i18n::Language;
use i18n::form::display as t;
use widgets::form::{Align, Anchors};
use widgets::widget::*;
use widgets::{Control, Fonts, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "display";
    pub const DISPLAY_GROUP: &str = "display_group";
    pub const FONT_SIZE_LABEL: &str = "font_size_label";
    pub const EXAMPLE_LABEL: &str = "display_example_label";
    pub const FONT_SIZE: &str = "font_size";
    pub const MODERN_FONT: &str = "modern_font";
    pub const APPEARANCE_LABEL: &str = "appearance_label";
    pub const APPEARANCE: &str = "appearance";
    pub const EXAMPLE_PANEL: &str = "display_example_panel";
    pub const EXAMPLE: &str = "display_example";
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
    window(
        id::FORM,
        443,
        289,
        Window {
            caption: tr(t::TITLE),
            border: Border::ToolWindow,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .children([group(id::DISPLAY_GROUP, tr(t::TITLE))
        .at(6, 6, 431, 277)
        .anchors(Anchors::ALL)
        .tab(0)
        .children([
            label(id::FONT_SIZE_LABEL, tr(t::FONT_SIZE_LABEL))
                .transparent()
                .at(6, 229, 100, 13)
                .anchors(anchor::LEFT_BOTTOM),
            label(id::EXAMPLE_LABEL, tr(t::EXAMPLE_LABEL)).transparent().at(222, 22, 133, 13),
            combo(id::FONT_SIZE, ComboStyle::DropDownList)
                .at(6, 248, 97, 21)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(1),
            // not in Paxon 3.11: the modern console font
            check(id::MODERN_FONT, tr(t::MODERN_FONT))
                .at(112, 250, 106, 17)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(2),
            // not in Paxon 3.11: light, dark or as the system is set
            label(id::APPEARANCE_LABEL, tr(t::APPEARANCE_LABEL))
                .transparent()
                .at(222, 229, 203, 13)
                .anchors(anchor::LEFT_BOTTOM),
            combo(id::APPEARANCE, ComboStyle::DropDownList)
                .at(222, 248, 125, 21)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(3),
            ctl(
                id::EXAMPLE_PANEL,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    ..Default::default()
                }),
            )
            .at(222, 41, 203, 179)
            .anchors(Anchors::ALL)
            .tab(4)
            .children([ctl(id::EXAMPLE, Kind::Console(Console::default()))
                .at(0, 0, 199, 175)
                .align(Align::Fill)
                .with(|c| c.font.name = "Fixedsys".into())
                .tab(0)]),
            tabs(id::COLOR_PAGES, id::OUTPUT_COLORS_PAGE).at(6, 18, 205, 209).tab(0).children([
                tab_page(id::OUTPUT_COLORS_PAGE, tr(t::OUTPUT_COLORS_PAGE)).children([
                    label(id::OUTPUT_BACKGROUND_LABEL, tr(t::OUTPUT_BACKGROUND_LABEL))
                        .transparent()
                        .at(42, 122, 151, 13),
                    label(id::OUTPUT_LOCAL_LABEL, tr(t::OUTPUT_LOCAL_LABEL))
                        .transparent()
                        .at(42, 83, 151, 13),
                    label(id::OUTPUT_STATUS_LABEL, tr(t::OUTPUT_STATUS_LABEL))
                        .transparent()
                        .at(42, 59, 151, 13),
                    label(id::OUTPUT_SENT_LABEL, tr(t::OUTPUT_SENT_LABEL))
                        .transparent()
                        .at(42, 35, 151, 13),
                    label(id::OUTPUT_RECEIVED_LABEL, tr(t::OUTPUT_RECEIVED_LABEL))
                        .transparent()
                        .at(42, 11, 151, 13),
                    line(id::OUTPUT_LINE, LineShape::Top).at(2, 108, 193, 3),
                    ctl(id::OUTPUT_RECEIVED, Kind::ColorButton)
                        .at(6, 6, 31, 23)
                        .color(color::WINDOW)
                        .tab(0),
                    button(id::OUTPUT_DEFAULTS, tr(t::OUTPUT_DEFAULTS)).at(88, 149, 103, 23).tab(5),
                    ctl(id::OUTPUT_BACKGROUND, Kind::ColorButton)
                        .at(6, 117, 31, 23)
                        .color(color::WINDOW)
                        .tab(4),
                    ctl(id::OUTPUT_LOCAL, Kind::ColorButton)
                        .at(6, 78, 31, 23)
                        .color(color::WINDOW)
                        .tab(3),
                    ctl(id::OUTPUT_STATUS, Kind::ColorButton)
                        .at(6, 54, 31, 23)
                        .color(color::WINDOW)
                        .tab(2),
                    ctl(id::OUTPUT_SENT, Kind::ColorButton)
                        .at(6, 30, 31, 23)
                        .color(color::WINDOW)
                        .tab(1),
                ]),
                tab_page(id::INPUT_COLORS_PAGE, tr(t::INPUT_COLORS_PAGE)).image(2).children([
                    label(id::INPUT_BACKGROUND_LABEL, tr(t::OUTPUT_BACKGROUND_LABEL))
                        .transparent()
                        .at(42, 73, 151, 13),
                    label(id::INPUT_NEW_LABEL, tr(t::INPUT_NEW_LABEL))
                        .transparent()
                        .at(42, 11, 151, 13),
                    label(id::INPUT_SENT_LABEL, tr(t::OUTPUT_SENT_LABEL))
                        .transparent()
                        .at(42, 35, 151, 13),
                    line(id::INPUT_LINE, LineShape::Top).at(2, 60, 193, 3),
                    ctl(id::INPUT_SENT, Kind::ColorButton)
                        .at(6, 30, 31, 23)
                        .color(color::WINDOW)
                        .tab(1),
                    ctl(id::INPUT_NEW, Kind::ColorButton)
                        .at(6, 6, 31, 23)
                        .color(color::WINDOW)
                        .tab(0),
                    ctl(id::INPUT_BACKGROUND, Kind::ColorButton)
                        .at(6, 69, 31, 23)
                        .color(color::WINDOW)
                        .tab(2),
                    button(id::INPUT_DEFAULTS, tr(t::OUTPUT_DEFAULTS)).at(88, 149, 103, 23).tab(3),
                ]),
                tab_page(id::MONITOR_COLORS_PAGE, tr(t::MONITOR_COLORS_PAGE)).image(1).children([
                    label(id::MONITOR_HEADER_RECEIVED_LABEL, tr(t::MONITOR_HEADER_RECEIVED_LABEL))
                        .transparent()
                        .at(42, 11, 151, 13),
                    label(id::MONITOR_DATA_LABEL, tr(t::MONITOR_DATA_LABEL))
                        .transparent()
                        .at(42, 59, 151, 13),
                    label(id::MONITOR_BACKGROUND_LABEL, tr(t::OUTPUT_BACKGROUND_LABEL))
                        .transparent()
                        .at(42, 122, 151, 13),
                    label(id::MONITOR_HEADER_SENT_LABEL, tr(t::MONITOR_HEADER_SENT_LABEL))
                        .transparent()
                        .at(42, 35, 151, 13),
                    line(id::MONITOR_LINE, LineShape::Top).at(2, 108, 193, 3),
                    label(id::MONITOR_LOCAL_LABEL, tr(i18n::form::monitor::LOCAL))
                        .transparent()
                        .at(42, 83, 151, 13),
                    ctl(id::MONITOR_DATA, Kind::ColorButton)
                        .at(6, 54, 31, 23)
                        .color(color::WINDOW)
                        .tab(2),
                    ctl(id::MONITOR_HEADER_RECEIVED, Kind::ColorButton)
                        .at(6, 6, 31, 23)
                        .color(color::WINDOW)
                        .tab(0),
                    ctl(id::MONITOR_HEADER_SENT, Kind::ColorButton)
                        .at(6, 30, 31, 23)
                        .color(color::WINDOW)
                        .tab(1),
                    ctl(id::MONITOR_BACKGROUND, Kind::ColorButton)
                        .at(6, 117, 31, 23)
                        .color(color::WINDOW)
                        .tab(3),
                    button(id::MONITOR_DEFAULTS, tr(t::OUTPUT_DEFAULTS))
                        .at(88, 149, 103, 23)
                        .tab(4),
                    ctl(id::MONITOR_LOCAL, Kind::ColorButton)
                        .at(6, 78, 31, 23)
                        .color(color::WINDOW)
                        .tab(5),
                ]),
            ]),
        ])])
    .finish(fonts)
}
