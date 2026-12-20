//! The message box; its buttons are added in code.

use super::dsl::{label, panel, window};
use i18n::Language;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "message_box";
    pub const MESSAGE_PANEL: &str = "message_panel";
    pub const MESSAGE: &str = "message";
    pub const BUTTON_PANEL: &str = "button_panel";
    /// A check box above the buttons, added in code (`dialogs::choice_box_checked`).
    pub const CHECK: &str = "check";

    /// The buttons, added in code (from 0, left to right).
    pub fn button(i: usize) -> String {
        format!("button_{i}")
    }
}

/// The form with the texts of `lang`, laid out.
pub fn build(_lang: Language, fonts: &Fonts) -> Control {
    window(
        id::FORM,
        289,
        129,
        Window {
            caption: "...".into(),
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
        panel(id::BUTTON_PANEL, Edge::None).at(0, 99, 289, 30).align(Align::Bottom).tab(1),
    ])
    .finish(fonts)
}
