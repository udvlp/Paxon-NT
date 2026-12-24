//! The settings page of the monitor.

use super::dsl::{check, combo, ctl, edit, group, label, line, window};
use i18n::Language;
use i18n::form::monitor as t;
use widgets::form::{Align, Anchors};
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "monitor";
    pub const MONITOR_GROUP: &str = "monitor_group";
    pub const EXAMPLE_LABEL: &str = "monitor_example_label";
    pub const SEPARATOR: &str = "separator";
    pub const UNPROTO: &str = "unproto";
    pub const INFORMATION: &str = "information";
    pub const INFORMATION_CONTENT: &str = "information_content";
    pub const INFORMATION_BINARY: &str = "information_binary";
    pub const LOCAL: &str = "local";
    pub const STATUS: &str = "status";
    pub const EXAMPLE_PANEL: &str = "monitor_example_panel";
    pub const EXAMPLE: &str = "monitor_example";
    pub const PORT_NUMBER: &str = "port_number";
    pub const FILTER_CALLS_LABEL: &str = "filter_calls_label";
    pub const FILTER_CALLS: &str = "filter_calls";
    pub const FILTER_CHANNEL_LABEL: &str = "filter_channel_label";
    pub const FILTER_CHANNEL: &str = "filter_channel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        435,
        277,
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
    .children([group(id::MONITOR_GROUP, tr(t::TITLE))
        .at(6, 6, 423, 264)
        .anchors(Anchors::ALL)
        .tab(0)
        .children([
            label(id::EXAMPLE_LABEL, tr(t::EXAMPLE_LABEL)).transparent().at(6, 150, 133, 13),
            line(id::SEPARATOR, LineShape::Left).at(211, 12, 2, 134),
            check(id::UNPROTO, tr(t::UNPROTO)).at(6, 81, 200, 16).tab(3),
            check(id::INFORMATION, tr(t::INFORMATION)).at(6, 18, 200, 16).tab(0),
            check(id::INFORMATION_CONTENT, tr(t::INFORMATION_CONTENT)).at(18, 39, 169, 16).tab(1),
            check(id::INFORMATION_BINARY, tr(t::INFORMATION_BINARY)).at(30, 60, 157, 16).tab(2),
            check(id::LOCAL, tr(t::LOCAL)).at(216, 18, 200, 16).tab(5),
            check(id::STATUS, tr(t::STATUS)).at(6, 102, 200, 16).tab(4),
            ctl(
                id::EXAMPLE_PANEL,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    ..Default::default()
                }),
            )
            .at(6, 169, 411, 88)
            .anchors(Anchors::ALL)
            .tab(9)
            .children([ctl(id::EXAMPLE, Kind::Console(Console::default()))
                .at(0, 0, 407, 84)
                .align(Align::Fill)
                .font("Paxon Small", -9)
                .tab(0)]),
            check(id::PORT_NUMBER, tr(t::PORT_NUMBER)).at(216, 39, 200, 16).tab(6),
            label(id::FILTER_CALLS_LABEL, tr(t::FILTER_CALLS_LABEL))
                .transparent()
                .at(216, 60, 200, 13),
            edit(id::FILTER_CALLS).at(216, 79, 201, 21).tab(7),
            label(id::FILTER_CHANNEL_LABEL, tr(t::FILTER_CHANNEL_LABEL))
                .transparent()
                .at(216, 106, 200, 13),
            combo(id::FILTER_CHANNEL, ComboStyle::DropDownList).at(216, 125, 201, 21).tab(8),
        ])])
    .finish(fonts)
}
