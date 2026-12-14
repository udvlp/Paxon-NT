//! The settings page of the folders and file transfers.

use super::dsl::{anchor, button, check, combo, edit, group, label, window};
use i18n::Language;
use i18n::form::files as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "files";
    pub const FOLDERS_GROUP: &str = "folders_group";
    pub const RECEIVE_FOLDER_LABEL: &str = "receive_folder_label";
    pub const REMOTE_FOLDER_LABEL: &str = "remote_folder_label";
    pub const RECEIVE_FOLDER: &str = "receive_folder";
    pub const REMOTE_FOLDER: &str = "remote_folder";
    pub const RECEIVE_BROWSE: &str = "receive_browse";
    pub const REMOTE_BROWSE: &str = "remote_browse";
    pub const AUTO_RECEIVE_GROUP: &str = "auto_receive_group";
    pub const AUTO_RECEIVE_LABEL: &str = "auto_receive_label";
    pub const AUTO_RECEIVE: &str = "auto_receive";
    pub const SEVEN_PLUS_GROUP: &str = "seven_plus_group";
    pub const DECODE_7PLUS: &str = "decode_7plus";
    pub const DELETE_7PLUS_PARTS: &str = "delete_7plus_parts";
    pub const TRANSFER_GROUP: &str = "transfer_group";
    pub const TRANSFER_WINDOW: &str = "transfer_window";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        443,
        281,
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
        group(id::FOLDERS_GROUP, tr(t::FOLDERS_GROUP))
            .at(6, 6, 431, 97)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(0)
            .children([
                label(id::RECEIVE_FOLDER_LABEL, tr(t::RECEIVE_FOLDER_LABEL))
                    .transparent()
                    .focus(id::RECEIVE_FOLDER)
                    .at(12, 27, lang.pick(67, 67, 84, 84, 84, 84), 13),
                label(id::REMOTE_FOLDER_LABEL, tr(t::REMOTE_FOLDER_LABEL))
                    .transparent()
                    .focus(id::REMOTE_FOLDER)
                    .at(12, 63, lang.pick(67, 67, 84, 84, 84, 84), 13),
                edit(id::RECEIVE_FOLDER)
                    .at(
                        lang.pick(78, 78, 98, 98, 98, 98),
                        24,
                        lang.pick(317, 317, 297, 297, 297, 297),
                        21,
                    )
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(0),
                edit(id::REMOTE_FOLDER)
                    .at(
                        lang.pick(78, 78, 98, 98, 98, 98),
                        60,
                        lang.pick(317, 317, 297, 297, 297, 297),
                        21,
                    )
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(1),
                button(id::RECEIVE_BROWSE, "...".into())
                    .at(400, 24, 21, 21)
                    .anchors(anchor::TOP_RIGHT)
                    .tab(2),
                button(id::REMOTE_BROWSE, "...".into())
                    .at(400, 60, 21, 21)
                    .anchors(anchor::TOP_RIGHT)
                    .tab(3),
            ]),
        // not in Paxon: which stations may start a reception with a header line (TR-3c)
        group(id::AUTO_RECEIVE_GROUP, tr(t::AUTO_RECEIVE_GROUP))
            .at(6, 109, 431, 61)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(1)
            .children([
                label(id::AUTO_RECEIVE_LABEL, tr(t::AUTO_RECEIVE_LABEL))
                    .transparent()
                    .focus(id::AUTO_RECEIVE)
                    .at(12, 18, 300, 13),
                combo(id::AUTO_RECEIVE, ComboStyle::DropDownList).at(12, 33, 200, 21).tab(0),
            ]),
        // not in Paxon: joining the parts of 7Plus files
        group(id::SEVEN_PLUS_GROUP, tr(t::SEVEN_PLUS_GROUP))
            .at(6, 176, 431, 61)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(2)
            .children([
                check(id::DECODE_7PLUS, tr(t::DECODE_7PLUS)).at(12, 18, 400, 17).tab(0),
                check(id::DELETE_7PLUS_PARTS, tr(t::DELETE_7PLUS_PARTS)).at(12, 38, 400, 17).tab(1),
            ]),
        group(id::TRANSFER_GROUP, tr(t::TRANSFER_GROUP))
            .at(6, 210, 431, 61)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .hidden()
            .tab(3)
            .children([check(id::TRANSFER_WINDOW, tr(t::TRANSFER_WINDOW))
                .at(12, 26, 260, 16)
                .disabled()
                .tab(0)]),
    ])
    .finish(fonts)
}
