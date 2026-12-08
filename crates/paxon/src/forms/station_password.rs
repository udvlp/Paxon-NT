//! The dialog of a password of a station.

use i18n::Language;
use i18n::form::station_password as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "station_password";
    pub const MY_CALL_LABEL: &str = "my_call_label";
    pub const KIND_LABEL: &str = "kind_label";
    pub const METHOD_LABEL: &str = "method_label";
    pub const PASSWORD_LABEL: &str = "password_label";
    pub const MY_CALL: &str = "my_call";
    pub const KIND: &str = "kind";
    pub const METHOD: &str = "method";
    pub const PASSWORD: &str = "password";
    pub const OK: &str = "ok";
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
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        }),
        Rect::new(0, 0, 397, 223),
    );
    form.child(
        id::MY_CALL_LABEL,
        Kind::Label(Label {
            caption: tr(t::MY_CALL_LABEL),
            transparent: true,
            focus_control: Some(id::MY_CALL.into()),
            ..Default::default()
        }),
        Rect::new(6, 9, 100, 13),
        |_| {},
    );
    form.child(
        id::KIND_LABEL,
        Kind::Label(Label {
            caption: tr(t::KIND_LABEL),
            transparent: true,
            focus_control: Some(id::KIND.into()),
            ..Default::default()
        }),
        Rect::new(138, 9, 100, 13),
        |_| {},
    );
    form.child(
        id::METHOD_LABEL,
        Kind::Label(Label {
            caption: tr(t::METHOD_LABEL),
            transparent: true,
            focus_control: Some(id::METHOD.into()),
            ..Default::default()
        }),
        Rect::new(270, 9, 100, 13),
        |_| {},
    );
    form.child(
        id::PASSWORD_LABEL,
        Kind::Label(Label {
            caption: tr(t::PASSWORD_LABEL),
            transparent: true,
            focus_control: Some(id::PASSWORD.into()),
            ..Default::default()
        }),
        Rect::new(6, 57, 43, 13),
        |_| {},
    );
    form.child(
        id::MY_CALL,
        Kind::ComboBox(ComboBox { char_case: CharCase::Upper, ..Default::default() }),
        Rect::new(6, 24, 121, 21),
        |c| {
            c.tab_order = Some(0);
        },
    );
    form.child(
        id::KIND,
        Kind::ComboBox(ComboBox { style: ComboStyle::DropDownList, ..Default::default() }),
        Rect::new(138, 24, 121, 21),
        |c| {
            c.tab_order = Some(1);
        },
    );
    form.child(
        id::METHOD,
        Kind::ComboBox(ComboBox { style: ComboStyle::DropDownList, ..Default::default() }),
        Rect::new(270, 24, 121, 21),
        |c| {
            c.tab_order = Some(2);
        },
    );
    form.child(
        id::PASSWORD,
        Kind::Edit(Edit {
            multiline: true,
            scroll_bars: ScrollBars::Vertical,
            want_returns: false,
            auto_select: false,
            ..Default::default()
        }),
        Rect::new(6, 72, 385, 109),
        |c| {
            c.font.name = "Courier New".into();
            c.tab_order = Some(3);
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
        Rect::new(120, 192, 79, 23),
        |c| {
            c.tab_order = Some(4);
        },
    );
    form.child(
        id::CANCEL,
        Kind::Button(Button {
            caption: tr(t::CANCEL),
            cancel: true,
            dialog_result: DialogResult::Cancel,
            ..Default::default()
        }),
        Rect::new(204, 192, 79, 23),
        |c| {
            c.tab_order = Some(5);
        },
    );
    form.layout(fonts);
    form
}
