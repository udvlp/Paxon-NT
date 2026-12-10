//! The question whether to overwrite or append to a file.

use super::dsl::{cancel, ctl, label, panel, window};
use i18n::Language;
use i18n::form::overwrite_append as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "overwrite_append";
    pub const MESSAGE_PANEL: &str = "message_panel";
    pub const MESSAGE: &str = "message";
    pub const BUTTON_PANEL: &str = "button_panel";
    pub const OVERWRITE: &str = "overwrite";
    pub const APPEND: &str = "append";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        289,
        129,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        panel(id::MESSAGE_PANEL, Edge::None).at(0, 0, 289, 99).align(Align::Fill).tab(0).children(
            [label(id::MESSAGE, "...".into())
                .text_align(HAlign::Center, VAlign::Center)
                .wrap()
                .at(24, 13, 241, 73)],
        ),
        panel(id::BUTTON_PANEL, Edge::None)
            .at(0, 99, 289, 30)
            .align(Align::Bottom)
            .tab(1)
            .children([
                ctl(
                    id::OVERWRITE,
                    Kind::Button(Button {
                        caption: tr(t::OVERWRITE),
                        dialog_result: DialogResult::Yes,
                        ..Default::default()
                    }),
                )
                .at(12, 0, 85, 23)
                .tab(2),
                ctl(
                    id::APPEND,
                    Kind::Button(Button {
                        caption: tr(t::APPEND),
                        default: true,
                        dialog_result: DialogResult::No,
                        ..Default::default()
                    }),
                )
                .at(102, 0, 85, 23)
                .tab(0),
                cancel(id::CANCEL, tr(t::CANCEL)).at(192, 0, 85, 23).tab(1),
            ]),
    ])
    .finish(fonts)
}
