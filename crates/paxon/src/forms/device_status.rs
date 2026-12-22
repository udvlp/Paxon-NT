//! The window with the state of the devices. Its list has a context menu (not in Paxon) that
//! calibrates a 6PACK TNC or a PR430; the program shows its items for those devices only.

use super::dsl::{ctl, window};
use i18n::Language;
use i18n::form::device_status as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "device_status";
    pub const DEVICE_LIST: &str = "device_list";
    pub const DEVICE_MENU: &str = "device_menu";
    pub const CALIBRATE: &str = "calibrate";
    pub const CALIBRATE_STOP: &str = "calibrate_stop";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let (calibrate, stop) = (tr(t::CALIBRATE), tr(t::CALIBRATE_STOP));
    window(
        id::FORM,
        375,
        79,
        Window {
            caption: tr(t::TITLE),
            border: Border::ResizableToolWindow,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            outer_size: Some((391, 118)),
            key_preview: true,
            active_control: Some(id::DEVICE_LIST.into()),
            ..Default::default()
        },
    )
    .children([ctl(
        id::DEVICE_LIST,
        Kind::ListView(ListView {
            columns: vec![
                Column { caption: tr(t::DEVICE_LIST_COLUMN_1), width: 82, ..Default::default() },
                Column { caption: tr(t::DEVICE_LIST_COLUMN_2), width: 84, ..Default::default() },
                // the state takes what a wider window gives
                Column {
                    caption: tr(t::DEVICE_LIST_COLUMN_3),
                    width: 185,
                    min_width: 185,
                    auto_size: true,
                    ..Default::default()
                },
            ],
            read_only: true,
            ..Default::default()
        }),
    )
    .at(0, 0, 375, 79)
    .align(Align::Fill)
    .tab(0)
    .with(move |c| {
        let item = |name: &str, caption: String| MenuItem {
            name: name.into(),
            caption,
            visible: false,
            ..MenuItem::default()
        };
        c.popup_menu = Some(id::DEVICE_MENU.into());
        c.menus = vec![PopupMenu {
            name: id::DEVICE_MENU.into(),
            images: None,
            items: vec![item(id::CALIBRATE, calibrate), item(id::CALIBRATE_STOP, stop)],
        }];
    })])
    .finish(fonts)
}
