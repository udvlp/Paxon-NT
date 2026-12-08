//! The note on a language of another version.

use i18n::Language;
use i18n::form::languages_version as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "languages_version";
    pub const MESSAGE_DE: &str = "message_de";
    pub const MESSAGE_EN: &str = "message_en";
    pub const OK: &str = "ok";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        }),
        Rect::new(0, 0, 331, 123),
    );
    form.child(
        id::MESSAGE_DE,
        Kind::Label(Label { caption: tr(t::MESSAGE_DE), word_wrap: true, ..Default::default() }),
        Rect::new(6, 12, 319, 26),
        |_| {},
    );
    form.child(
        id::MESSAGE_EN,
        Kind::Label(Label { caption: tr(t::MESSAGE_EN), word_wrap: true, ..Default::default() }),
        Rect::new(6, 54, 319, 26),
        |_| {},
    );
    form.child(
        id::OK,
        Kind::Button(Button {
            caption: tr(t::OK),
            default: true,
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
        Rect::new(126, 96, 79, 23),
        |c| {
            c.tab_order = Some(0);
        },
    );
    form.layout(fonts);
    form
}
