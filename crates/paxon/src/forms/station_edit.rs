//! The dialog of a new callsign in the station database.

use i18n::Language;
use i18n::form::station_edit as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "station_edit";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const CALL_GROUP: &str = "call_group";
    pub const CALL: &str = "call";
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
        Rect::new(0, 0, 175, 90),
    );
    form.child(
        id::OK,
        Kind::Button(Button {
            caption: tr(t::OK),
            default: true,
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
        Rect::new(6, 63, 79, 23),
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
        Rect::new(90, 63, 79, 23),
        |c| {
            c.tab_order = Some(2);
        },
    );
    form.child(
        id::CALL_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::CALL_GROUP), ..Default::default() }),
        Rect::new(6, 6, 163, 52),
        |c| {
            c.tab_order = Some(0);
            c.child(
                id::CALL,
                Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                Rect::new(6, 18, 151, 23),
                |c| {
                    c.font.name = "Fixedsys".into();
                    c.font.height = -12;
                    c.tab_order = Some(0);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
