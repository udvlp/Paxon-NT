//! The window with the state of the devices.

use i18n::Language;
use i18n::form::device_status as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "device_status";
    pub const DEVICE_LIST: &str = "device_list";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            border: Border::ResizableToolWindow,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            outer_size: Some((391, 118)),
            stay_on_top: true,
            key_preview: true,
            active_control: Some(id::DEVICE_LIST.into()),
            ..Default::default()
        }),
        Rect::new(0, 0, 375, 79),
    );
    form.child(
        id::DEVICE_LIST,
        Kind::ListView(ListView {
            columns: vec![
                Column { caption: tr(t::DEVICE_LIST_COLUMN_1), width: 80, ..Default::default() },
                Column { caption: tr(t::DEVICE_LIST_COLUMN_2), width: 84, ..Default::default() },
                Column { caption: tr(t::DEVICE_LIST_COLUMN_3), width: 185, ..Default::default() },
            ],
            read_only: true,
            ..Default::default()
        }),
        Rect::new(0, 0, 375, 79),
        |c| {
            c.align = Align::Fill;
            c.tab_order = Some(0);
        },
    );
    form.layout(fonts);
    form
}
