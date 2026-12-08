//! The list of remote commands to allow.

use i18n::Language;
use i18n::form::remote_commands as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "remote_commands";
    pub const REMOTE_COMMANDS_GROUP: &str = "remote_commands_group";
    pub const COMMANDS: &str = "commands";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            border: Border::None,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            ..Default::default()
        }),
        Rect::new(0, 0, 351, 252),
    );
    form.child(
        id::REMOTE_COMMANDS_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::REMOTE_COMMANDS_GROUP), ..Default::default() }),
        Rect::new(0, 0, 351, 252),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(0);
            c.child(
                id::COMMANDS,
                Kind::ListView(ListView {
                    columns: vec![
                        Column {
                            caption: tr(t::COMMANDS_COLUMN_1),
                            width: 100,
                            ..Default::default()
                        },
                        Column {
                            caption: tr(t::COMMANDS_COLUMN_2),
                            width: 200,
                            ..Default::default()
                        },
                    ],
                    checkboxes: true,
                    four_state: true,
                    read_only: true,
                    ..Default::default()
                }),
                Rect::new(6, 15, 339, 231),
                |c| {
                    c.anchors = Anchors::ALL;
                    c.tab_order = Some(0);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
