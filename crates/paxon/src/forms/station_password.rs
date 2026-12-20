//! The dialog of a password of a station.

use super::dsl::{cancel, combo, ctl, label, ok, window};
use i18n::Language;
use i18n::form::station_password as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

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
    window(
        id::FORM,
        397,
        234,
        Window {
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
        },
    )
    .children([
        label(id::MY_CALL_LABEL, tr(t::MY_CALL_LABEL))
            .transparent()
            .focus(id::MY_CALL)
            .at(6, 9, 110, 13),
        label(id::KIND_LABEL, tr(t::KIND_LABEL)).transparent().focus(id::KIND).at(138, 9, 100, 13),
        label(id::METHOD_LABEL, tr(t::METHOD_LABEL))
            .transparent()
            .focus(id::METHOD)
            .at(270, 9, 100, 13),
        label(id::PASSWORD_LABEL, tr(t::PASSWORD_LABEL))
            .transparent()
            .focus(id::PASSWORD)
            .at(6, 61, 121, 13),
        ctl(
            id::MY_CALL,
            Kind::ComboBox(Box::new(ComboBox { char_case: CharCase::Upper, ..Default::default() })),
        )
        .at(6, 28, 121, 21)
        .tab(0),
        combo(id::KIND, ComboStyle::DropDownList).at(138, 28, 121, 21).tab(1),
        combo(id::METHOD, ComboStyle::DropDownList).at(270, 28, 121, 21).tab(2),
        ctl(
            id::PASSWORD,
            Kind::Edit(Edit {
                multiline: true,
                scroll_bars: ScrollBars::Vertical,
                want_returns: false,
                auto_select: false,
                ..Default::default()
            }),
        )
        .at(6, 80, 385, 109)
        .with(|c| c.font.name = "Courier New".into())
        .tab(3),
        ok(id::OK, tr(t::OK)).at(120, 200, 79, 23).tab(4),
        cancel(id::CANCEL, tr(t::CANCEL)).at(204, 200, 79, 23).tab(5),
    ])
    .finish(fonts)
}
