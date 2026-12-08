//! The question whether to overwrite or append to a file.

use i18n::Language;
use i18n::form::overwrite_append as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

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
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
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
            c.child(
                id::OVERWRITE,
                Kind::Button(Button {
                    caption: tr(t::OVERWRITE),
                    dialog_result: DialogResult::Yes,
                    ..Default::default()
                }),
                Rect::new(12, 0, 85, 23),
                |c| {
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::APPEND,
                Kind::Button(Button {
                    caption: tr(t::APPEND),
                    default: true,
                    dialog_result: DialogResult::No,
                    ..Default::default()
                }),
                Rect::new(102, 0, 85, 23),
                |c| {
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::CANCEL,
                Kind::Button(Button {
                    caption: tr(t::CANCEL),
                    cancel: true,
                    dialog_result: DialogResult::Cancel,
                    ..Default::default()
                }),
                Rect::new(192, 0, 85, 23),
                |c| {
                    c.tab_order = Some(1);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
