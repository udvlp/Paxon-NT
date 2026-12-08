//! The settings page of the folders and file transfers.

use i18n::Language;
use i18n::form::files as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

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
    pub const TRANSFER_GROUP: &str = "transfer_group";
    pub const TRANSFER_WINDOW: &str = "transfer_window";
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
        id::FOLDERS_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::FOLDERS_GROUP), ..Default::default() }),
        Rect::new(6, 6, 431, 97),
        |c| {
            c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
            c.tab_order = Some(0);
            c.child(
                id::RECEIVE_FOLDER_LABEL,
                Kind::Label(Label {
                    caption: tr(t::RECEIVE_FOLDER_LABEL),
                    transparent: true,
                    focus_control: Some(id::RECEIVE_FOLDER.into()),
                    ..Default::default()
                }),
                Rect::new(12, 27, lang.pick(67, 67, 74), 13),
                |_| {},
            );
            c.child(
                id::REMOTE_FOLDER_LABEL,
                Kind::Label(Label {
                    caption: tr(t::REMOTE_FOLDER_LABEL),
                    transparent: true,
                    focus_control: Some(id::REMOTE_FOLDER.into()),
                    ..Default::default()
                }),
                Rect::new(12, 63, lang.pick(67, 67, 74), 13),
                |_| {},
            );
            c.child(
                id::RECEIVE_FOLDER,
                Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                Rect::new(lang.pick(78, 78, 88), 24, lang.pick(317, 317, 307), 21),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::REMOTE_FOLDER,
                Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                Rect::new(lang.pick(78, 78, 88), 60, lang.pick(317, 317, 307), 21),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::RECEIVE_BROWSE,
                Kind::Button(Button { caption: "...".into(), ..Default::default() }),
                Rect::new(400, 24, 21, 21),
                |c| {
                    c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::REMOTE_BROWSE,
                Kind::Button(Button { caption: "...".into(), ..Default::default() }),
                Rect::new(400, 60, 21, 21),
                |c| {
                    c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
                    c.tab_order = Some(3);
                },
            );
        },
    );
    form.child(
        id::TRANSFER_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::TRANSFER_GROUP), ..Default::default() }),
        Rect::new(6, 210, 431, 61),
        |c| {
            c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
            c.visible = false;
            c.tab_order = Some(1);
            c.child(
                id::TRANSFER_WINDOW,
                Kind::CheckBox(CheckBox { caption: tr(t::TRANSFER_WINDOW), ..Default::default() }),
                Rect::new(12, 26, 241, 16),
                |c| {
                    c.enabled = false;
                    c.tab_order = Some(0);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
