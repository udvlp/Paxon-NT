//! The command window (Escape in the main window).

use super::dsl::{button, cancel, ctl, line, window};
use i18n::Language;
use i18n::form::command as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "command";
    pub const SEPARATOR: &str = "separator";
    pub const CONNECT: &str = "connect";
    pub const DISCONNECT: &str = "disconnect";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        150,
        121,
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
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        line(id::SEPARATOR, LineShape::Top).at(6, 75, 137, 2),
        ctl(
            id::CONNECT,
            Kind::Button(Button {
                caption: tr(t::CONNECT),
                dialog_result: DialogResult::Ok,
                ..Default::default()
            }),
        )
        .at(36, 12, 79, 23)
        .tab(0),
        button(id::DISCONNECT, tr(t::DISCONNECT)).at(36, 42, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(36, 87, 79, 23).tab(2),
    ])
    .finish(fonts)
}
