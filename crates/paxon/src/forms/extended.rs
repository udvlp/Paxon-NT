//! The settings page of the extended settings.

use super::dsl::{check, group, window};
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
    pub const TOOLBAR_GROUP: &str = "toolbar_group";
    pub const HIGH_COLOR: &str = "high_color";
    pub const PGP_GROUP: &str = "pgp_group";
    pub const UPDATE_GROUP: &str = "update_group";
    pub const UPDATE_CHECK: &str = "update_check";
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
        group(id::STATION_ID_GROUP, tr(t::STATION_ID_GROUP)).at(6, 102, 235, 79).tab(1).children([
            check(id::SEND_SID, tr(t::SEND_SID)).multiline().at(12, 18, 193, 15).tab(0),
            check(id::HIDE_SENT_SID, tr(t::HIDE_SENT_SID)).multiline().at(12, 36, 193, 15).tab(1),
            check(id::HIDE_RECEIVED_SID, tr(t::HIDE_RECEIVED_SID))
                .multiline()
                .at(12, 54, 193, 15)
                .tab(2),
        ]),
        group(id::TOOLBAR_GROUP, tr(t::TOOLBAR_GROUP)).at(6, 192, 235, 67).tab(2).children([
            check(id::HIGH_COLOR, tr(t::HIGH_COLOR)).multiline().at(12, 18, 214, 43).tab(0),
        ]),
        group(id::PGP_GROUP, tr(t::PGP_GROUP)).at(6, 6, 235, 85).tab(0).children([
            check(id::PGP_COLLECT_KEYS, tr(t::PGP_COLLECT_KEYS))
                .multiline()
                .at(12, 18, 217, 30)
                .tab(0),
            check(id::PGP_SIMPLE_OUTPUT, tr(t::PGP_SIMPLE_OUTPUT))
                .multiline()
                .at(12, 48, 217, 31)
                .tab(1),
        ]),
        // not in Paxon 3: the right half of the page was empty
        group(id::UPDATE_GROUP, tr(t::UPDATE_GROUP)).at(247, 6, 190, 55).tab(3).children([check(
            id::UPDATE_CHECK,
            tr(t::UPDATE_CHECK),
        )
        .multiline()
        .at(12, 18, 172, 30)
        .tab(0)]),
    ])
    .finish(fonts)
}
