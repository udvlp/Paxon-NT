//! The message box; its buttons are added in code.

use i18n::Language;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "message_box";
    pub const MESSAGE_PANEL: &str = "message_panel";
    pub const MESSAGE: &str = "message";
    pub const BUTTON_PANEL: &str = "button_panel";

    /// The buttons, added in code (from 0, left to right).
    pub fn button(i: usize) -> String {
        format!("button_{i}")
    }
}

/// The form with the texts of `lang`, laid out.
pub fn build(_lang: Language, fonts: &Fonts) -> Control {
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: "...".into(),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            stay_on_top: true,
            ..Default::default()
        }),
        Rect::new(0, 0, 289, 129),
    );
    form.child(
        id::MESSAGE_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
        Rect::new(0, 0, 289, 99),
        |c| {
            c.align = Align::Fill;
            c.tab_order = Some(0);
            c.child(
                id::MESSAGE,
                Kind::Label(Label {
                    caption: "...".into(),
                    align: HAlign::Center,
                    valign: VAlign::Center,
                    word_wrap: true,
                    ..Default::default()
                }),
                Rect::new(24, 13, 241, 73),
                |_| {},
            );
        },
    );
    form.child(
        id::BUTTON_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
        Rect::new(0, 99, 289, 30),
        |c| {
            c.align = Align::Bottom;
            c.tab_order = Some(1);
        },
    );
    form.layout(fonts);
    form
}
