//! The settings page of the extended settings.

use super::dsl::{anchor, check, group, window};
use i18n::Language;
use i18n::form::extended as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "extended";
    pub const STATION_ID_GROUP: &str = "station_id_group";
    pub const SEND_SID: &str = "send_sid";
    pub const HIDE_SENT_SID: &str = "hide_sent_sid";
    pub const HIDE_RECEIVED_SID: &str = "hide_received_sid";
    pub const PGP_GROUP: &str = "pgp_group";
    pub const UPDATE_GROUP: &str = "update_group";
    pub const UPDATE_CHECK: &str = "update_check";
    pub const CORE_GROUP: &str = "core_group";
    pub const CORE_KEEP_RUNNING: &str = "core_keep_running";
    pub const MORE_WINDOWS: &str = "more_windows";
    pub const PGP_COLLECT_KEYS: &str = "pgp_collect_keys";
    pub const PGP_SIMPLE_OUTPUT: &str = "pgp_simple_output";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        443,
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
    .children([
        group(id::STATION_ID_GROUP, tr(t::STATION_ID_GROUP)).at(6, 104, 235, 85).tab(1).children([
            check(id::SEND_SID, tr(t::SEND_SID)).multiline().at(12, 18, 214, 17).tab(0),
            check(id::HIDE_SENT_SID, tr(t::HIDE_SENT_SID)).multiline().at(12, 39, 214, 17).tab(1),
            check(id::HIDE_RECEIVED_SID, tr(t::HIDE_RECEIVED_SID))
                .multiline()
                .at(12, 60, 214, 17)
                .tab(2),
        ]),
        group(id::PGP_GROUP, tr(t::PGP_GROUP)).at(6, 6, 235, 89).tab(0).children([
            check(id::PGP_COLLECT_KEYS, tr(t::PGP_COLLECT_KEYS))
                .multiline()
                .at(12, 18, 217, 33)
                .tab(0),
            check(id::PGP_SIMPLE_OUTPUT, tr(t::PGP_SIMPLE_OUTPUT))
                .multiline()
                .at(12, 51, 217, 33)
                .tab(1),
        ]),
        // not in Paxon 3: the right half of the page was empty
        // a wider page widens the groups on the right
        group(id::UPDATE_GROUP, tr(t::UPDATE_GROUP))
            .at(247, 6, 190, 74)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(3)
            .children([check(id::UPDATE_CHECK, tr(t::UPDATE_CHECK))
                .multiline()
                .at(12, 18, 172, 49)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .tab(0)]),
        // not in Paxon 3: the core of its own
        group(id::CORE_GROUP, tr(t::CORE_GROUP))
            .at(247, 86, 190, 125)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(4)
            .children([
                check(id::CORE_KEEP_RUNNING, tr(t::CORE_KEEP_RUNNING))
                    .multiline()
                    .at(12, 18, 172, 49)
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(0),
                check(id::MORE_WINDOWS, tr(t::MORE_WINDOWS))
                    .multiline()
                    .at(12, 69, 172, 49)
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(1),
            ]),
    ])
    .finish(fonts)
}
