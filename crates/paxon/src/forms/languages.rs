//! The dialog that picks the language.

use i18n::Language;
use i18n::form::languages as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "languages";
    pub const PROMPT_DE: &str = "prompt_de";
    pub const PROMPT_EN: &str = "prompt_en";
    pub const PROMPT_FR: &str = "prompt_fr";
    pub const LANGUAGE_LIST: &str = "language_list";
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
        Rect::new(0, 0, 221, 157),
    );
    form.child(
        id::PROMPT_DE,
        Kind::Label(Label { caption: tr(t::PROMPT_DE), ..Default::default() }),
        Rect::new(6, 6, 211, 13),
        |_| {},
    );
    form.child(
        id::PROMPT_EN,
        Kind::Label(Label { caption: tr(t::PROMPT_EN), ..Default::default() }),
        Rect::new(6, 21, 211, 13),
        |_| {},
    );
    form.child(
        id::PROMPT_FR,
        Kind::Label(Label { caption: tr(t::PROMPT_FR), ..Default::default() }),
        Rect::new(6, 36, 211, 13),
        |_| {},
    );
    form.child(
        id::LANGUAGE_LIST,
        Kind::ListView(ListView {
            columns: vec![Column {
                caption: tr(t::LANGUAGE_LIST_COLUMN_1),
                width: 190,
                ..Default::default()
            }],
            show_headers: false,
            read_only: true,
            double_click_events: true,
            ..Default::default()
        }),
        Rect::new(6, 54, 211, 73),
        |c| {
            c.tab_order = Some(0);
        },
    );
    form.child(
        id::OK,
        Kind::Button(Button {
            caption: tr(t::OK),
            default: true,
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
        Rect::new(72, 132, 79, 23),
        |c| {
            c.enabled = false;
            c.tab_order = Some(1);
        },
    );
    form.layout(fonts);
    form
}
