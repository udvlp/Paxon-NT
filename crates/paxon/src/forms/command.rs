//! The command window (Escape in the main window).

use i18n::Language;
use i18n::form::command as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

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
            key_preview: true,
            ..Default::default()
        }),
        Rect::new(0, 0, 150, 121),
    );
    form.child(
        id::SEPARATOR,
        Kind::Line(Line { shape: LineShape::Top, ..Default::default() }),
        Rect::new(6, 75, 137, 2),
        |_| {},
    );
    form.child(
        id::CONNECT,
        Kind::Button(Button {
            caption: tr(t::CONNECT),
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
        Rect::new(36, 12, 79, 23),
        |c| {
            c.tab_order = Some(0);
        },
    );
    form.child(
        id::DISCONNECT,
        Kind::Button(Button { caption: tr(t::DISCONNECT), ..Default::default() }),
        Rect::new(36, 42, 79, 23),
        |c| {
            c.tab_order = Some(1);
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
        Rect::new(36, 87, 79, 23),
        |c| {
            c.tab_order = Some(2);
        },
    );
    form.layout(fonts);
    form
}
