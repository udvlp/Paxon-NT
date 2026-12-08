//! The dialog of an own callsign and where it is used.

use i18n::Language;
use i18n::form::callsign as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "callsign";
    pub const SSIDS_LABEL: &str = "ssids_label";
    pub const CALL_LABEL: &str = "call_label";
    pub const CALL: &str = "call";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const SSIDS: &str = "ssids";
    pub const SSID_06: &str = "ssid_06";
    pub const SSID_10: &str = "ssid_10";
    pub const SSID_14: &str = "ssid_14";
    pub const SSID_03: &str = "ssid_03";
    pub const SSID_08: &str = "ssid_08";
    pub const SSID_07: &str = "ssid_07";
    pub const SSID_11: &str = "ssid_11";
    pub const SSID_15: &str = "ssid_15";
    pub const SSID_04: &str = "ssid_04";
    pub const SSID_00: &str = "ssid_00";
    pub const SSID_05: &str = "ssid_05";
    pub const SSID_09: &str = "ssid_09";
    pub const SSID_02: &str = "ssid_02";
    pub const SSID_13: &str = "ssid_13";
    pub const SSID_01: &str = "ssid_01";
    pub const SSID_12: &str = "ssid_12";
    pub const ALL: &str = "all";
    pub const NONE: &str = "none";

    /// The check boxes of the SSIDs 0 to 15.
    pub const SSID_BOXES: [&str; 16] = [
        SSID_00, SSID_01, SSID_02, SSID_03, SSID_04, SSID_05, SSID_06, SSID_07, SSID_08, SSID_09,
        SSID_10, SSID_11, SSID_12, SSID_13, SSID_14, SSID_15,
    ];
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        }),
        Rect::new(0, 0, 277, 214),
    );
    form.child(
        id::SSIDS_LABEL,
        Kind::Label(Label { caption: tr(t::SSIDS_LABEL), ..Default::default() }),
        Rect::new(6, 57, 175, 13),
        |_| {},
    );
    form.child(
        id::CALL_LABEL,
        Kind::Label(Label { caption: tr(t::CALL_LABEL), ..Default::default() }),
        Rect::new(6, 9, 175, 13),
        |_| {},
    );
    form.child(
        id::CALL,
        Kind::Edit(Edit { word_wrap: false, char_case: CharCase::Upper, ..Default::default() }),
        Rect::new(6, 24, 176, 21),
        |c| {
            c.font.name = "Fixedsys".into();
            c.font.height = -12;
            c.tab_order = Some(0);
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
        Rect::new(192, 24, 79, 23),
        |c| {
            c.tab_order = Some(2);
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
        Rect::new(192, 54, 79, 23),
        |c| {
            c.tab_order = Some(3);
        },
    );
    form.child(
        id::SSIDS,
        Kind::Panel(Panel {
            outer_edge: Edge::Sunken,
            inner_edge: Edge::Raised,
            ..Default::default()
        }),
        Rect::new(6, 72, 177, 137),
        |c| {
            c.tab_order = Some(1);
            c.child(
                id::SSID_06,
                Kind::CheckBox(CheckBox {
                    caption: "  -6".into(),
                    left_text: true,
                    tag: 6,
                    ..Default::default()
                }),
                Rect::new(48, 56, 35, 16),
                |c| {
                    c.tab_order = Some(6);
                },
            );
            c.child(
                id::SSID_10,
                Kind::CheckBox(CheckBox {
                    caption: "-10".into(),
                    left_text: true,
                    tag: 10,
                    ..Default::default()
                }),
                Rect::new(88, 56, 35, 16),
                |c| {
                    c.tab_order = Some(10);
                },
            );
            c.child(
                id::SSID_14,
                Kind::CheckBox(CheckBox {
                    caption: "-14".into(),
                    left_text: true,
                    tag: 14,
                    ..Default::default()
                }),
                Rect::new(128, 56, 35, 16),
                |c| {
                    c.tab_order = Some(14);
                },
            );
            c.child(
                id::SSID_03,
                Kind::CheckBox(CheckBox {
                    caption: "  -3".into(),
                    left_text: true,
                    tag: 3,
                    ..Default::default()
                }),
                Rect::new(8, 80, 35, 16),
                |c| {
                    c.tab_order = Some(3);
                },
            );
            c.child(
                id::SSID_08,
                Kind::CheckBox(CheckBox {
                    caption: "  -8".into(),
                    left_text: true,
                    tag: 8,
                    ..Default::default()
                }),
                Rect::new(88, 8, 35, 16),
                |c| {
                    c.tab_order = Some(8);
                },
            );
            c.child(
                id::SSID_07,
                Kind::CheckBox(CheckBox {
                    caption: "  -7".into(),
                    left_text: true,
                    tag: 7,
                    ..Default::default()
                }),
                Rect::new(48, 80, 35, 16),
                |c| {
                    c.tab_order = Some(7);
                },
            );
            c.child(
                id::SSID_11,
                Kind::CheckBox(CheckBox {
                    caption: "-11".into(),
                    left_text: true,
                    tag: 11,
                    ..Default::default()
                }),
                Rect::new(88, 80, 35, 16),
                |c| {
                    c.tab_order = Some(11);
                },
            );
            c.child(
                id::SSID_15,
                Kind::CheckBox(CheckBox {
                    caption: "-15".into(),
                    left_text: true,
                    tag: 15,
                    ..Default::default()
                }),
                Rect::new(128, 80, 35, 16),
                |c| {
                    c.tab_order = Some(15);
                },
            );
            c.child(
                id::SSID_04,
                Kind::CheckBox(CheckBox {
                    caption: "  -4".into(),
                    left_text: true,
                    tag: 4,
                    ..Default::default()
                }),
                Rect::new(48, 8, 35, 16),
                |c| {
                    c.tab_order = Some(4);
                },
            );
            c.child(
                id::SSID_00,
                Kind::CheckBox(CheckBox {
                    caption: "  -0".into(),
                    left_text: true,
                    ..Default::default()
                }),
                Rect::new(8, 8, 35, 16),
                |c| {
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::SSID_05,
                Kind::CheckBox(CheckBox {
                    caption: "  -5".into(),
                    left_text: true,
                    tag: 5,
                    ..Default::default()
                }),
                Rect::new(48, 32, 35, 16),
                |c| {
                    c.tab_order = Some(5);
                },
            );
            c.child(
                id::SSID_09,
                Kind::CheckBox(CheckBox {
                    caption: "  -9".into(),
                    left_text: true,
                    tag: 9,
                    ..Default::default()
                }),
                Rect::new(88, 32, 35, 16),
                |c| {
                    c.tab_order = Some(9);
                },
            );
            c.child(
                id::SSID_02,
                Kind::CheckBox(CheckBox {
                    caption: "  -2".into(),
                    left_text: true,
                    tag: 2,
                    ..Default::default()
                }),
                Rect::new(8, 56, 35, 16),
                |c| {
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::SSID_13,
                Kind::CheckBox(CheckBox {
                    caption: "-13".into(),
                    left_text: true,
                    tag: 13,
                    ..Default::default()
                }),
                Rect::new(128, 32, 35, 16),
                |c| {
                    c.tab_order = Some(13);
                },
            );
            c.child(
                id::SSID_01,
                Kind::CheckBox(CheckBox {
                    caption: "  -1".into(),
                    left_text: true,
                    tag: 1,
                    ..Default::default()
                }),
                Rect::new(8, 32, 35, 16),
                |c| {
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::SSID_12,
                Kind::CheckBox(CheckBox {
                    caption: "-12".into(),
                    left_text: true,
                    tag: 12,
                    ..Default::default()
                }),
                Rect::new(128, 8, 35, 16),
                |c| {
                    c.tab_order = Some(12);
                },
            );
            c.child(
                id::ALL,
                Kind::Button(Button { caption: tr(t::ALL), ..Default::default() }),
                Rect::new(6, 105, 79, 23),
                |c| {
                    c.tab_order = Some(16);
                },
            );
            c.child(
                id::NONE,
                Kind::Button(Button { caption: tr(t::NONE), ..Default::default() }),
                Rect::new(90, 105, 79, 23),
                |c| {
                    c.tab_order = Some(17);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
