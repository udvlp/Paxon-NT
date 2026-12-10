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
                    .at(12, 27, lang.pick(67, 67, 74), 13),
                label(id::REMOTE_FOLDER_LABEL, tr(t::REMOTE_FOLDER_LABEL))
                    .transparent()
                    .focus(id::REMOTE_FOLDER)
                    .at(12, 63, lang.pick(67, 67, 74), 13),
                edit(id::RECEIVE_FOLDER)
                    .at(lang.pick(78, 78, 88), 24, lang.pick(317, 317, 307), 21)
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(0),
                edit(id::REMOTE_FOLDER)
                    .at(lang.pick(78, 78, 88), 60, lang.pick(317, 317, 307), 21)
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
        group(id::TRANSFER_GROUP, tr(t::TRANSFER_GROUP))
            .at(6, 210, 431, 61)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .hidden()
            .tab(2)
            .children([check(id::TRANSFER_WINDOW, tr(t::TRANSFER_WINDOW))
                .at(12, 26, 241, 16)
                .disabled()
                .tab(0)]),
    ])
    .finish(fonts)
}
