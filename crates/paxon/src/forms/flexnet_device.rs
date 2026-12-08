//! The properties of a PC/FlexNet device.

use i18n::Language;
use i18n::form::flexnet_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "flexnet_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const CHANNELS_LABEL: &str = "channels_label";
    pub const HEADING: &str = "heading";
    pub const CHANNELS: &str = "channels";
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
            placement: Placement::CenterOnOwner,
            active_control: Some(id::CHANNELS.into()),
            ..Default::default()
        }),
        Rect::new(0, 0, 404, 285),
    );
    form.child(
        id::PAGES,
        Kind::Tabs(Tabs { active_page: id::DEVICE_PAGE.into(), ..Default::default() }),
        Rect::new(6, 6, 391, 247),
        |c| {
            c.tab_order = Some(0);
            c.child(
                id::DEVICE_PAGE,
                Kind::TabPage(TabPage { caption: tr(t::DEVICE_PAGE), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::CHANNELS_LABEL,
                        Kind::Label(Label { caption: tr(t::CHANNELS_LABEL), ..Default::default() }),
                        Rect::new(24, 56, 33, 13),
                        |_| {},
                    );
                    c.child(
                        id::HEADING,
                        Kind::Label(Label {
                            caption: tr(t::HEADING),
                            word_wrap: true,
                            ..Default::default()
                        }),
                        Rect::new(24, 24, 345, 31),
                        |_| {},
                    );
                    c.child(
                        id::CHANNELS,
                        Kind::ListBox(ListBox {
                            extended_select: false,
                            item_height: 13,
                            ..Default::default()
                        }),
                        Rect::new(24, 72, 337, 116),
                        |c| {
                            c.tab_order = Some(0);
                        },
                    );
                },
            );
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
        Rect::new(234, 258, 79, 23),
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
        Rect::new(318, 258, 79, 23),
        |c| {
            c.tab_order = Some(2);
            c.tab_stop = Some(false);
        },
    );
    form.layout(fonts);
    form
}
