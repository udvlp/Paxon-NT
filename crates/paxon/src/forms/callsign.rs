//! The dialog of an own callsign and where it is used.

use super::dsl::{button, cancel, ctl, label, ok, panel, window};
use i18n::Language;
use i18n::form::callsign as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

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
    // the box of SSID n: in column n / 4, row n % 4 (put in in the order of the DFM)
    let ssid = |n: usize| {
        let caption = if n < 10 { format!("  -{n}") } else { format!("-{n}") };
        let kind = Kind::CheckBox(CheckBox {
            caption,
            left_text: true,
            tag: n as i64,
            ..Default::default()
        });
        let (column, row) = ((n / 4) as i32, (n % 4) as i32);
        ctl(id::SSID_BOXES[n], kind).at(8 + 40 * column, 8 + 24 * row, 35, 16).tab(n as i32)
    };
    window(
        id::FORM,
        277,
        214,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        label(id::SSIDS_LABEL, tr(t::SSIDS_LABEL)).at(6, 57, 175, 13),
        label(id::CALL_LABEL, tr(t::CALL_LABEL)).at(6, 9, 175, 13),
        ctl(
            id::CALL,
            Kind::Edit(Edit { word_wrap: false, char_case: CharCase::Upper, ..Default::default() }),
        )
        .at(6, 24, 176, 21)
        .font("Fixedsys", -12)
        .tab(0),
        ok(id::OK, tr(t::OK)).at(192, 24, 79, 23).tab(2),
        cancel(id::CANCEL, tr(t::CANCEL)).at(192, 54, 79, 23).tab(3),
        panel(id::SSIDS, Edge::Sunken)
            .inner(Edge::Raised)
            .at(6, 72, 177, 137)
            .tab(1)
            .children([6, 10, 14, 3, 8, 7, 11, 15, 4, 0, 5, 9, 2, 13, 1, 12].map(ssid))
            .children([
                button(id::ALL, tr(t::ALL)).at(6, 105, 79, 23).tab(16),
                button(id::NONE, tr(t::NONE)).at(90, 105, 79, 23).tab(17),
            ]),
    ])
    .finish(fonts)
}
