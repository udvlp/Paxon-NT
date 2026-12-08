//! The properties of a hostmode TNC.

use i18n::Language;
use i18n::form::hostmode_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "hostmode_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const DEINIT_LABEL: &str = "deinit_label";
    pub const INIT_LABEL: &str = "init_label";
    pub const BAUD_RATE_LABEL: &str = "baud_rate_label";
    pub const PORT_LABEL: &str = "port_label";
    pub const DEINIT: &str = "deinit";
    pub const INIT: &str = "init";
    pub const BAUD_RATE: &str = "baud_rate";
    pub const PORT: &str = "port";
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
                minimize: false,
                maximize: false,
                help: true,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            key_preview: true,
            active_control: Some(id::PORT.into()),
            ..Default::default()
        }),
        Rect::new(0, 0, 403, 286),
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
                        id::DEINIT_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::DEINIT_LABEL),
                            focus_control: Some(id::DEINIT.into()),
                            ..Default::default()
                        }),
                        Rect::new(198, 69, 169, 13),
                        |_| {},
                    );
                    c.child(
                        id::INIT_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::INIT_LABEL),
                            focus_control: Some(id::INIT.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 69, 169, 13),
                        |_| {},
                    );
                    c.child(
                        id::BAUD_RATE_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::BAUD_RATE_LABEL),
                            focus_control: Some(id::BAUD_RATE.into()),
                            ..Default::default()
                        }),
                        Rect::new(102, 15, 73, 13),
                        |_| {},
                    );
                    c.child(
                        id::PORT_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::PORT_LABEL),
                            focus_control: Some(id::PORT.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 15, 69, 13),
                        |_| {},
                    );
                    c.child(
                        id::DEINIT,
                        Kind::Edit(Edit {
                            multiline: true,
                            scroll_bars: ScrollBars::Both,
                            word_wrap: false,
                            auto_select: false,
                            ..Default::default()
                        }),
                        Rect::new(198, 84, 169, 121),
                        |c| {
                            c.tab_order = Some(3);
                        },
                    );
                    c.child(
                        id::INIT,
                        Kind::Edit(Edit {
                            multiline: true,
                            scroll_bars: ScrollBars::Both,
                            word_wrap: false,
                            auto_select: false,
                            ..Default::default()
                        }),
                        Rect::new(12, 84, 169, 121),
                        |c| {
                            c.tab_order = Some(2);
                        },
                    );
                    c.child(
                        id::BAUD_RATE,
                        Kind::ComboBox(ComboBox {
                            style: ComboStyle::DropDownList,
                            ..Default::default()
                        }),
                        Rect::new(102, 30, 73, 21),
                        |c| {
                            c.tab_order = Some(1);
                        },
                    );
                    c.child(
                        id::PORT,
                        Kind::ComboBox(ComboBox {
                            style: ComboStyle::DropDownList,
                            ..Default::default()
                        }),
                        Rect::new(12, 30, 73, 21),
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
