//! The general settings page.

use super::dsl::{anchor, button, check, combo, ctl, group, label, window};
use i18n::Language;
use i18n::form::general as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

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
    pub const TIMESTAMP: &str = "timestamp";
    pub const FIREWALL_GROUP: &str = "firewall_group";
    pub const INCOMING_LABEL: &str = "incoming_label";
    pub const INCOMING: &str = "incoming";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        445,
        268,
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
    .children([
        // a wider page widens the list, the groups on the right stay at its edge
        group(id::CALLSIGNS_GROUP, tr(t::CALLSIGNS_GROUP))
            .at(6, 6, 259, 130)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(0)
            .children([
                ctl(
                    id::CALLSIGNS,
                    Kind::ListView(ListView {
                        columns: vec![
                            Column {
                                caption: tr(t::CALLSIGNS_COLUMN_1),
                                width: 77,
                                ..Default::default()
                            },
                            Column {
                                caption: tr(t::CALLSIGNS_COLUMN_2),
                                width: 147,
                                ..Default::default()
                            },
                        ],
                        read_only: true,
                        double_click_events: true,
                        ..Default::default()
                    }),
                )
                .at(6, 18, 247, 76)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .tab(0),
                button(id::EDIT_CALLSIGN, tr(t::EDIT_CALLSIGN)).at(6, 99, 78, 23).tab(1),
                button(id::ADD_CALLSIGN, tr(t::ADD_CALLSIGN)).at(90, 99, 78, 23).tab(2),
                button(id::REMOVE_CALLSIGN, tr(t::REMOVE_CALLSIGN)).at(174, 99, 78, 23).tab(3),
            ]),
        // not in Paxon: the timestamp switch below the local echo, the firewall lower
        group(id::IO_GROUP, tr(t::IO_GROUP))
            .at(276, 6, 163, 109)
            .anchors(anchor::TOP_RIGHT)
            .tab(1)
            .children([
                label(id::CHANNELS_LABEL, tr(t::CHANNELS_LABEL)).transparent().at(6, 18, 60, 13),
                label(id::LINES_LABEL, tr(t::LINES_LABEL)).transparent().at(84, 18, 60, 13),
                ctl(
                    id::CHANNELS_UPDOWN,
                    Kind::UpDown(UpDown {
                        buddy: Some(id::CHANNELS.into()),
                        min: config::MIN_CHANNELS.into(),
                        max: config::MAX_CHANNELS.into(),
                        position: config::MIN_CHANNELS.into(),
                        thousands: false,
                        ..Default::default()
                    }),
                )
                .at(47, 33, 13, 21)
                .tab(0),
                ctl(
                    id::CHANNELS,
                    Kind::Edit(Edit {
                        text: "1".into(),
                        word_wrap: false,
                        max_length: 2,
                        ..Default::default()
                    }),
                )
                .at(6, 33, 41, 21)
                .tab(1),
                ctl(
                    id::LINES,
                    Kind::Edit(Edit {
                        text: "500".into(),
                        word_wrap: false,
                        max_length: 5,
                        ..Default::default()
                    }),
                )
                .at(84, 33, 59, 21)
                .tab(2),
                ctl(
                    id::LINES_UPDOWN,
                    Kind::UpDown(UpDown {
                        buddy: Some(id::LINES.into()),
                        min: config::MIN_CONSOLE_ROWS.into(),
                        max: config::MAX_CONSOLE_ROWS.into(),
                        position: config::MIN_CONSOLE_ROWS.into(),
                        increment: 50,
                        thousands: false,
                    }),
                )
                .at(143, 33, 12, 21)
                .tab(3),
                check(id::LOCAL_ECHO, tr(t::LOCAL_ECHO)).at(6, 63, 97, 18).tab(4),
                check(id::TIMESTAMP, tr(t::TIMESTAMP)).at(6, 84, 97, 18).tab(5),
            ]),
        group(id::FIREWALL_GROUP, tr(t::FIREWALL_GROUP))
            .at(276, 123, 163, 61)
            .anchors(anchor::TOP_RIGHT)
            .tab(2)
            .children([
                label(id::INCOMING_LABEL, tr(t::INCOMING_LABEL)).transparent().at(6, 18, 157, 13),
                combo(id::INCOMING, ComboStyle::DropDownList).at(6, 33, 151, 21).tab(0),
            ]),
    ])
    .finish(fonts)
}
