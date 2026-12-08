//! The dialog that picks the kind of a new device.

use i18n::Language;
use i18n::form::add_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "add_device";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const KINDS: &str = "kinds";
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
                minimize: false,
                maximize: false,
                help: true,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        }),
        Rect::new(0, 0, 175, 127),
    );
    form.child(
        id::OK,
        Kind::Button(Button {
            caption: tr(t::OK),
            default: true,
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
        Rect::new(6, 102, 79, 23),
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
        Rect::new(90, 102, 79, 23),
        |c| {
            c.tab_order = Some(2);
            c.tab_stop = Some(false);
        },
    );
    form.child(
        id::KINDS,
        Kind::ListBox(ListBox {
            extended_select: false,
            item_height: 15,
            owner_draw: true,
            double_click_events: true,
            ..Default::default()
        }),
        Rect::new(6, 6, 165, 91),
        |c| {
            c.tab_order = Some(0);
        },
    );
    form.layout(fonts);
    form
}
