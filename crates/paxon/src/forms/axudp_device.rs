//! The properties of an AXUDP device.

use i18n::Language;
use i18n::form::axudp_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "axudp_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const HOST_LABEL: &str = "host_label";
    pub const REMOTE_PORT_LABEL: &str = "remote_port_label";
    pub const LOCAL_PORT_LABEL: &str = "local_port_label";
    pub const KEEPALIVE_LABEL: &str = "keepalive_label";
    pub const HOST: &str = "host";
    pub const REMOTE_PORT: &str = "remote_port";
    pub const LOCAL_PORT: &str = "local_port";
    pub const KEEPALIVE: &str = "keepalive";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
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
            ..Default::default()
        }),
        Rect::new(0, 0, 403, 328),
    );
    form.child(
        id::PAGES,
        Kind::Tabs(Tabs { active_page: id::DEVICE_PAGE.into(), ..Default::default() }),
        Rect::new(6, 6, 391, 289),
        |c| {
            c.tab_order = Some(0);
            c.child(
                id::DEVICE_PAGE,
                Kind::TabPage(TabPage { caption: tr(t::DEVICE_PAGE), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::STATUS,
                        Kind::Label(Label {
                            caption: tr(t::STATUS),
                            word_wrap: true,
                            transparent: true,
                            ..Default::default()
                        }),
                        Rect::new(12, 12, 355, 26),
                        |_| {},
                    );
                    c.child(
                        id::HOST_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::HOST_LABEL),
                            transparent: true,
                            focus_control: Some(id::HOST.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 46, 355, 13),
                        |_| {},
                    );
                    c.child(
                        id::REMOTE_PORT_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::REMOTE_PORT_LABEL),
                            transparent: true,
                            focus_control: Some(id::REMOTE_PORT.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 92, 169, 13),
                        |_| {},
                    );
                    c.child(
                        id::LOCAL_PORT_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::LOCAL_PORT_LABEL),
                            transparent: true,
                            focus_control: Some(id::LOCAL_PORT.into()),
                            ..Default::default()
                        }),
                        Rect::new(198, 92, 169, 13),
                        |_| {},
                    );
                    c.child(
                        id::KEEPALIVE_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::KEEPALIVE_LABEL),
                            transparent: true,
                            focus_control: Some(id::KEEPALIVE.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 138, 355, 13),
                        |_| {},
                    );
                    c.child(
                        id::HOST,
                        Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                        Rect::new(12, 62, 355, 21),
                        |c| {
                            c.tab_order = Some(0);
                        },
                    );
                    c.child(
                        id::REMOTE_PORT,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(12, 108, 80, 21),
                        |c| {
                            c.tab_order = Some(1);
                        },
                    );
                    c.child(
                        id::LOCAL_PORT,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(198, 108, 80, 21),
                        |c| {
                            c.tab_order = Some(2);
                        },
                    );
                    c.child(
                        id::KEEPALIVE,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(12, 154, 80, 21),
                        |c| {
                            c.tab_order = Some(3);
                        },
                    );
                },
            );
            c.child(
                id::AX25_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::AX25_PAGE),
                    image_index: Some(1),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::MAX_FRAME_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::MAX_FRAME_LABEL),
                            transparent: true,
                            focus_control: Some(id::MAX_FRAME.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 16, 260, 13),
                        |_| {},
                    );
                    c.child(
                        id::RTT_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::RTT_LABEL),
                            transparent: true,
                            focus_control: Some(id::RTT.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 44, 260, 13),
                        |_| {},
                    );
                    c.child(
                        id::TRIES_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::TRIES_LABEL),
                            transparent: true,
                            focus_control: Some(id::TRIES.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 72, 260, 13),
                        |_| {},
                    );
                    c.child(
                        id::T2_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::T2_LABEL),
                            transparent: true,
                            focus_control: Some(id::T2.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 100, 260, 13),
                        |_| {},
                    );
                    c.child(
                        id::T3_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::T3_LABEL),
                            transparent: true,
                            focus_control: Some(id::T3.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 128, 260, 13),
                        |_| {},
                    );
                    c.child(
                        id::I_POLL_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::I_POLL_LABEL),
                            transparent: true,
                            focus_control: Some(id::I_POLL.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 156, 260, 13),
                        |_| {},
                    );
                    c.child(
                        id::MAX_LINKS_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::MAX_LINKS_LABEL),
                            transparent: true,
                            focus_control: Some(id::MAX_LINKS.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 184, 260, 13),
                        |_| {},
                    );
                    c.child(
                        id::MAX_FRAME,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(280, 12, 60, 21),
                        |c| {
                            c.tab_order = Some(0);
                        },
                    );
                    c.child(
                        id::RTT,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(280, 40, 60, 21),
                        |c| {
                            c.tab_order = Some(1);
                        },
                    );
                    c.child(
                        id::TRIES,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(280, 68, 60, 21),
                        |c| {
                            c.tab_order = Some(2);
                        },
                    );
                    c.child(
                        id::T2,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(280, 96, 60, 21),
                        |c| {
                            c.tab_order = Some(3);
                        },
                    );
                    c.child(
                        id::T3,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(280, 124, 60, 21),
                        |c| {
                            c.tab_order = Some(4);
                        },
                    );
                    c.child(
                        id::I_POLL,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(280, 152, 60, 21),
                        |c| {
                            c.tab_order = Some(5);
                        },
                    );
                    c.child(
                        id::MAX_LINKS,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(280, 180, 60, 21),
                        |c| {
                            c.tab_order = Some(6);
                        },
                    );
                    c.child(
                        id::DIGIPEAT,
                        Kind::CheckBox(CheckBox { caption: tr(t::DIGIPEAT), ..Default::default() }),
                        Rect::new(12, 210, 260, 17),
                        |c| {
                            c.tab_order = Some(7);
                        },
                    );
                    c.child(
                        id::UI_POLL,
                        Kind::CheckBox(CheckBox { caption: tr(t::UI_POLL), ..Default::default() }),
                        Rect::new(12, 234, 260, 17),
                        |c| {
                            c.tab_order = Some(8);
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
        Rect::new(234, 300, 79, 23),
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
        Rect::new(318, 300, 79, 23),
        |c| {
            c.tab_order = Some(2);
            c.tab_stop = Some(false);
        },
    );
    form.layout(fonts);
    form
}
