//! The properties of a KISS or 6PACK TNC.

use i18n::Language;
use i18n::form::tnc_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "tnc_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const PORT_LABEL: &str = "port_label";
    pub const BAUD_RATE_LABEL: &str = "baud_rate_label";
    pub const TX_DELAY_LABEL: &str = "tx_delay_label";
    pub const PERSIST_LABEL: &str = "persist_label";
    pub const SLOT_TIME_LABEL: &str = "slot_time_label";
    pub const TX_TAIL_LABEL: &str = "tx_tail_label";
    pub const KISS_PORT_LABEL: &str = "kiss_port_label";
    pub const PORT: &str = "port";
    pub const BAUD_RATE: &str = "baud_rate";
    pub const TX_DELAY: &str = "tx_delay";
    pub const PERSIST: &str = "persist";
    pub const SLOT_TIME: &str = "slot_time";
    pub const TX_TAIL: &str = "tx_tail";
    pub const FULL_DUPLEX: &str = "full_duplex";
    pub const RTS_CTS: &str = "rts_cts";
    pub const SEND_PARAMS: &str = "send_params";
    pub const KISS_PORT: &str = "kiss_port";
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
                        id::PORT_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::PORT_LABEL),
                            transparent: true,
                            focus_control: Some(id::PORT.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 46, 169, 13),
                        |_| {},
                    );
                    c.child(
                        id::BAUD_RATE_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::BAUD_RATE_LABEL),
                            transparent: true,
                            focus_control: Some(id::BAUD_RATE.into()),
                            ..Default::default()
                        }),
                        Rect::new(198, 46, 169, 13),
                        |_| {},
                    );
                    c.child(
                        id::TX_DELAY_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::TX_DELAY_LABEL),
                            transparent: true,
                            focus_control: Some(id::TX_DELAY.into()),
                            ..Default::default()
                        }),
                        Rect::new(12, 92, 85, 13),
                        |_| {},
                    );
                    c.child(
                        id::PERSIST_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::PERSIST_LABEL),
                            transparent: true,
                            focus_control: Some(id::PERSIST.into()),
                            ..Default::default()
                        }),
                        Rect::new(101, 92, 85, 13),
                        |_| {},
                    );
                    c.child(
                        id::SLOT_TIME_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::SLOT_TIME_LABEL),
                            transparent: true,
                            focus_control: Some(id::SLOT_TIME.into()),
                            ..Default::default()
                        }),
                        Rect::new(190, 92, 85, 13),
                        |_| {},
                    );
                    c.child(
                        id::TX_TAIL_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::TX_TAIL_LABEL),
                            transparent: true,
                            focus_control: Some(id::TX_TAIL.into()),
                            ..Default::default()
                        }),
                        Rect::new(279, 92, 88, 13),
                        |_| {},
                    );
                    c.child(
                        id::KISS_PORT_LABEL,
                        Kind::Label(Label {
                            caption: tr(t::KISS_PORT_LABEL),
                            transparent: true,
                            focus_control: Some(id::KISS_PORT.into()),
                            ..Default::default()
                        }),
                        Rect::new(198, 166, 85, 13),
                        |_| {},
                    );
                    c.child(
                        id::PORT,
                        Kind::ComboBox(ComboBox::default()),
                        Rect::new(12, 62, 169, 21),
                        |c| {
                            c.tab_order = Some(0);
                        },
                    );
                    c.child(
                        id::BAUD_RATE,
                        Kind::ComboBox(ComboBox::default()),
                        Rect::new(198, 62, 100, 21),
                        |c| {
                            c.tab_order = Some(1);
                        },
                    );
                    c.child(
                        id::TX_DELAY,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(12, 108, 50, 21),
                        |c| {
                            c.tab_order = Some(2);
                        },
                    );
                    c.child(
                        id::PERSIST,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(101, 108, 50, 21),
                        |c| {
                            c.tab_order = Some(3);
                        },
                    );
                    c.child(
                        id::SLOT_TIME,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(190, 108, 50, 21),
                        |c| {
                            c.tab_order = Some(4);
                        },
                    );
                    c.child(
                        id::TX_TAIL,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(279, 108, 50, 21),
                        |c| {
                            c.tab_order = Some(5);
                        },
                    );
                    c.child(
                        id::FULL_DUPLEX,
                        Kind::CheckBox(CheckBox {
                            caption: tr(t::FULL_DUPLEX),
                            ..Default::default()
                        }),
                        Rect::new(12, 140, 169, 17),
                        |c| {
                            c.tab_order = Some(6);
                        },
                    );
                    c.child(
                        id::RTS_CTS,
                        Kind::CheckBox(CheckBox { caption: tr(t::RTS_CTS), ..Default::default() }),
                        Rect::new(198, 140, 169, 17),
                        |c| {
                            c.tab_order = Some(7);
                        },
                    );
                    c.child(
                        id::SEND_PARAMS,
                        Kind::CheckBox(CheckBox {
                            caption: tr(t::SEND_PARAMS),
                            ..Default::default()
                        }),
                        Rect::new(12, 164, 169, 17),
                        |c| {
                            c.tab_order = Some(8);
                        },
                    );
                    c.child(
                        id::KISS_PORT,
                        Kind::Edit(Edit {
                            word_wrap: false,
                            numbers_only: true,
                            ..Default::default()
                        }),
                        Rect::new(290, 162, 40, 21),
                        |c| {
                            c.tab_order = Some(9);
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
