//! The properties of the soundmodem: the sound devices, the mode, the transmit level, the
//! error correction, how the transmitter is keyed, the channel access. Paxon's own form, laid out as the TNC form.

use super::dsl::{B, cancel, check, combo, ctl, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::soundmodem_device as t;
use widgets::color::{self, Rgb};
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "soundmodem_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const INPUT_LABEL: &str = "input_label";
    pub const INPUT: &str = "input";
    pub const INPUT_CHANNEL_LABEL: &str = "input_channel_label";
    pub const INPUT_CHANNEL: &str = "input_channel";
    pub const OUTPUT_LABEL: &str = "output_label";
    pub const OUTPUT: &str = "output";
    pub const OUTPUT_CHANNEL_LABEL: &str = "output_channel_label";
    pub const OUTPUT_CHANNEL: &str = "output_channel";
    pub const MODE_LABEL: &str = "mode_label";
    pub const MODE: &str = "mode";
    pub const LEVEL_LABEL: &str = "level_label";
    pub const LEVEL: &str = "level";
    pub const FEC_LABEL: &str = "fec_label";
    pub const FEC: &str = "fec";
    pub const EMPHASIS_LABEL: &str = "emphasis_label";
    pub const EMPHASIS: &str = "emphasis";
    pub const PTT_LABEL: &str = "ptt_label";
    pub const PTT: &str = "ptt";
    pub const PTT_PORT_LABEL: &str = "ptt_port_label";
    pub const PTT_PORT: &str = "ptt_port";
    pub const GPIO_LABEL: &str = "gpio_label";
    pub const GPIO: &str = "gpio";
    pub const CIV_ADDRESS_LABEL: &str = "civ_address_label";
    pub const CIV_ADDRESS: &str = "civ_address";
    pub const CIV_OWN_LABEL: &str = "civ_own_label";
    pub const CIV_OWN: &str = "civ_own";
    pub const CIV_BAUD_LABEL: &str = "civ_baud_label";
    pub const CIV_BAUD: &str = "civ_baud";
    pub const TX_DELAY_LABEL: &str = "tx_delay_label";
    pub const TX_DELAY: &str = "tx_delay";
    pub const PERSIST_LABEL: &str = "persist_label";
    pub const PERSIST: &str = "persist";
    pub const SLOT_TIME_LABEL: &str = "slot_time_label";
    pub const SLOT_TIME: &str = "slot_time";
    pub const TX_TAIL_LABEL: &str = "tx_tail_label";
    pub const TX_TAIL: &str = "tx_tail";
    pub const FULL_DUPLEX: &str = "full_duplex";
    pub const HINT: &str = "hint";
    pub const SIGNAL_PAGE: &str = "signal_page";
    pub const SIGNAL_LEVEL_LABEL: &str = "signal_level_label";
    pub const SIGNAL_LEVEL: &str = "signal_level";
    pub const SIGNAL_DB: &str = "signal_db";
    pub const SIGNAL_STATE_LABEL: &str = "signal_state_label";
    pub const SIGNAL_STATE: &str = "signal_state";
    pub const SIGNAL_CHANNEL_LABEL: &str = "signal_channel_label";
    pub const SIGNAL_CHANNEL: &str = "signal_channel";
    pub const SIGNAL_FRAMES_LABEL: &str = "signal_frames_label";
    pub const SIGNAL_FRAMES: &str = "signal_frames";
    pub const SIGNAL_CORRECTED_LABEL: &str = "signal_corrected_label";
    pub const SIGNAL_CORRECTED: &str = "signal_corrected";
    pub const SIGNAL_DAMAGED_LABEL: &str = "signal_damaged_label";
    pub const SIGNAL_DAMAGED: &str = "signal_damaged";
    pub const SIGNAL_LAST_LABEL: &str = "signal_last_label";
    pub const SIGNAL_LAST: &str = "signal_last";
    pub const SIGNAL_LAST_CORRECTED: &str = "signal_last_corrected";
    pub const SIGNAL_TEST_LABEL: &str = "signal_test_label";
    pub const SIGNAL_TEST: &str = "signal_test";
    pub const SIGNAL_TEST_LAST: &str = "signal_test_last";
    pub const SIGNAL_HINT: &str = "signal_hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
    pub use crate::forms::device_name::*;
}

/// The texts of the AX.25 page.
const AX25_TEXTS: super::shared::Ax25Texts = super::shared::Ax25Texts {
    page: t::AX25_PAGE,
    max_frame: t::MAX_FRAME_LABEL,
    rtt: t::RTT_LABEL,
    tries: t::TRIES_LABEL,
    min_outage: t::MIN_OUTAGE_LABEL,
    t2: t::T2_LABEL,
    t3: t::T3_LABEL,
    i_poll: t::I_POLL_LABEL,
    max_links: t::MAX_LINKS_LABEL,
    version: t::VERSION_LABEL,
    max_frame_ext: t::MAX_FRAME_EXT_LABEL,
    digipeat: t::DIGIPEAT,
    ui_poll: t::UI_POLL,
};

/// The colour of the level gauge, and while the sound card is overdriven.
pub const LEVEL_COLOR: Rgb = Rgb::new(0, 160, 80);
pub const CLIPPED_COLOR: Rgb = Rgb::new(208, 48, 48);
/// The lowest level the gauge shows, in dB.
pub const LEVEL_MIN: i64 = -60;

/// How the modem receives while the device runs: filled by the program
/// (`device_page::show_signal`). `hint`: what is said below.
pub(super) fn signal_page(lang: Language, hint: i18n::Id, rows: Rows) -> B {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let name =
        |name: &str, text: i18n::Id, y: i32| label(name, tr(text)).transparent().at(12, y, 150, 13);
    let value = |name: &str, y: i32| {
        label(name, String::new()).no_accel().transparent().at(168, y, 199, 13)
    };
    let all = rows == Rows::All;
    // (without the rows between them the ones below go up)
    let (damaged, last, below) = if all { (144, 180, 300) } else { (120, 156, 192) };
    let page = tab_page(id::SIGNAL_PAGE, tr(t::SIGNAL_PAGE)).children([
        name(id::SIGNAL_LEVEL_LABEL, t::SIGNAL_LEVEL_LABEL, 12),
        ctl(
            id::SIGNAL_LEVEL,
            Kind::Gauge(Gauge {
                min: LEVEL_MIN,
                max: 0,
                progress: LEVEL_MIN,
                fore: LEVEL_COLOR,
                back: color::WINDOW,
                border: true,
                show_text: false,
            }),
        )
        .at(168, 13, 140, 13),
        label(id::SIGNAL_DB, String::new()).no_accel().transparent().at(316, 12, 51, 13),
        name(id::SIGNAL_STATE_LABEL, t::SIGNAL_STATE_LABEL, 36),
        value(id::SIGNAL_STATE, 36),
        name(id::SIGNAL_CHANNEL_LABEL, t::SIGNAL_CHANNEL_LABEL, 60),
        value(id::SIGNAL_CHANNEL, 60),
        name(id::SIGNAL_FRAMES_LABEL, t::SIGNAL_FRAMES_LABEL, 96),
        value(id::SIGNAL_FRAMES, 96),
        name(id::SIGNAL_DAMAGED_LABEL, t::SIGNAL_DAMAGED_LABEL, damaged),
        value(id::SIGNAL_DAMAGED, damaged),
        name(id::SIGNAL_LAST_LABEL, t::SIGNAL_LAST_LABEL, last),
        value(id::SIGNAL_LAST, last),
        label(id::SIGNAL_HINT, tr(hint)).transparent().wrap().at(12, below, 355, 84),
    ]);
    if !all {
        return page;
    }
    page.children([
        name(id::SIGNAL_CORRECTED_LABEL, t::SIGNAL_CORRECTED_LABEL, 120),
        value(id::SIGNAL_CORRECTED, 120),
        value(id::SIGNAL_LAST_CORRECTED, 204),
        name(id::SIGNAL_TEST_LABEL, t::SIGNAL_TEST_LABEL, 240),
        value(id::SIGNAL_TEST, 240),
        value(id::SIGNAL_TEST_LAST, 264),
    ])
}

/// What the page Reception shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rows {
    All,
    /// Not what was corrected, and no bit errors: the modem does not tell them.
    Few,
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let label_for =
        |name: &str, text: i18n::Id, focus: &str| label(name, tr(text)).transparent().focus(focus);
    let hex = |name: &str| {
        let edit = Edit { max_length: 3, char_case: CharCase::Upper, ..Default::default() };
        ctl(name, Kind::Edit(edit)).hidden()
    };
    window(
        id::FORM,
        403,
        424 + AX25_EXTRA_HEIGHT,
        Window {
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
        },
    )
    .children([
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 384 + AX25_EXTRA_HEIGHT).tab(0).children([
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE))
                .children([
                    label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                    label_for(id::INPUT_LABEL, t::INPUT_LABEL, id::INPUT).at(12, 44, 261, 13),
                    label_for(id::INPUT_CHANNEL_LABEL, t::CHANNEL_LABEL, id::INPUT_CHANNEL)
                        .at(279, 44, 88, 13),
                    label_for(id::OUTPUT_LABEL, t::OUTPUT_LABEL, id::OUTPUT).at(12, 91, 261, 13),
                    label_for(id::OUTPUT_CHANNEL_LABEL, t::CHANNEL_LABEL, id::OUTPUT_CHANNEL)
                        .at(279, 91, 88, 13),
                    label_for(id::MODE_LABEL, t::MODE_LABEL, id::MODE).at(12, 138, 169, 13),
                    label_for(id::LEVEL_LABEL, t::LEVEL_LABEL, id::LEVEL).at(198, 138, 169, 13),
                    label_for(id::FEC_LABEL, t::FEC_LABEL, id::FEC).at(12, 185, 169, 13),
                    label_for(id::EMPHASIS_LABEL, t::EMPHASIS_LABEL, id::EMPHASIS)
                        .at(198, 185, 169, 13),
                    label_for(id::PTT_LABEL, t::PTT_LABEL, id::PTT).at(12, 232, 94, 13),
                    label_for(id::PTT_PORT_LABEL, t::PTT_PORT_LABEL, id::PTT_PORT)
                        .at(112, 232, 186, 13),
                    label_for(id::GPIO_LABEL, t::GPIO_LABEL, id::GPIO).at(304, 232, 63, 13),
                    label_for(id::TX_DELAY_LABEL, t::TX_DELAY_LABEL, id::TX_DELAY)
                        .at(12, 279, 94, 13),
                    label_for(id::PERSIST_LABEL, t::PERSIST_LABEL, id::PERSIST)
                        .at(112, 279, 80, 13),
                    label_for(id::SLOT_TIME_LABEL, t::SLOT_TIME_LABEL, id::SLOT_TIME)
                        .at(198, 279, 92, 13),
                    label_for(id::TX_TAIL_LABEL, t::TX_TAIL_LABEL, id::TX_TAIL)
                        .at(296, 279, 80, 13),
                    label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 326, 355, 52),
                    // in place of the hint while the PTT goes over CI-V
                    label_for(id::CIV_ADDRESS_LABEL, t::CIV_ADDRESS_LABEL, id::CIV_ADDRESS)
                        .at(12, 326, 114, 13)
                        .hidden(),
                    label_for(id::CIV_OWN_LABEL, t::CIV_OWN_LABEL, id::CIV_OWN)
                        .at(132, 326, 126, 13)
                        .hidden(),
                    label_for(id::CIV_BAUD_LABEL, t::CIV_BAUD_LABEL, id::CIV_BAUD)
                        .at(264, 326, 103, 13)
                        .hidden(),
                    hex(id::CIV_ADDRESS).at(12, 345, 50, 21).tab(16),
                    hex(id::CIV_OWN).at(132, 345, 50, 21).tab(17),
                    combo(id::CIV_BAUD, ComboStyle::DropDownList)
                        .at(264, 345, 90, 21)
                        .hidden()
                        .tab(18),
                    combo(id::INPUT, ComboStyle::DropDownList).at(12, 63, 261, 21).tab(0),
                    combo(id::INPUT_CHANNEL, ComboStyle::DropDownList).at(279, 63, 88, 21).tab(1),
                    combo(id::OUTPUT, ComboStyle::DropDownList).at(12, 110, 261, 21).tab(2),
                    combo(id::OUTPUT_CHANNEL, ComboStyle::DropDownList).at(279, 110, 88, 21).tab(3),
                    combo(id::MODE, ComboStyle::DropDownList).at(12, 157, 169, 21).tab(4),
                    edit(id::LEVEL).numbers().at(198, 157, 50, 21).tab(5),
                    check(id::FULL_DUPLEX, tr(t::FULL_DUPLEX)).at(256, 159, 111, 17).tab(6),
                    combo(id::FEC, ComboStyle::DropDownList).at(12, 204, 169, 21).tab(7),
                    // (it can be negative)
                    edit(id::EMPHASIS).at(198, 204, 50, 21).tab(8),
                    combo(id::PTT, ComboStyle::DropDownList).at(12, 251, 94, 21).tab(9),
                    combo(id::PTT_PORT, ComboStyle::DropDown).at(112, 251, 186, 21).tab(10),
                    edit(id::GPIO).numbers().at(304, 251, 50, 21).tab(11),
                    edit(id::TX_DELAY).numbers().at(12, 298, 50, 21).tab(12),
                    edit(id::PERSIST).numbers().at(112, 298, 50, 21).tab(13),
                    edit(id::SLOT_TIME).numbers().at(198, 298, 50, 21).tab(14),
                    edit(id::TX_TAIL).numbers().at(296, 298, 50, 21).tab(15),
                ])
                .children(super::shared::device_name(tr(t::NAME_LABEL), (12, 386), 355, 19)),
            super::shared::ax25_page(lang, &AX25_TEXTS),
            signal_page(lang, t::SIGNAL_HINT, Rows::All),
        ]),
        ok(id::OK, tr(t::OK)).at(234, 395 + AX25_EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(318, 395 + AX25_EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
