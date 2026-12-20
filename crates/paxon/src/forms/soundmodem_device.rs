//! The properties of the soundmodem: the sound devices, the mode, the transmit level, the
//! error correction, how the transmitter is keyed, the channel access. Paxon's own form, laid out as the TNC form.

use super::dsl::{cancel, check, combo, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::soundmodem_device as t;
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
    pub const OUTPUT_LABEL: &str = "output_label";
    pub const OUTPUT: &str = "output";
    pub const MODE_LABEL: &str = "mode_label";
    pub const MODE: &str = "mode";
    pub const LEVEL_LABEL: &str = "level_label";
    pub const LEVEL: &str = "level";
    pub const FEC_LABEL: &str = "fec_label";
    pub const FEC: &str = "fec";
    pub const PTT_LABEL: &str = "ptt_label";
    pub const PTT: &str = "ptt";
    pub const PTT_PORT_LABEL: &str = "ptt_port_label";
    pub const PTT_PORT: &str = "ptt_port";
    pub const GPIO_LABEL: &str = "gpio_label";
    pub const GPIO: &str = "gpio";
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
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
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

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let label_for =
        |name: &str, text: i18n::Id, focus: &str| label(name, tr(text)).transparent().focus(focus);
    window(
        id::FORM,
        403,
        367 + AX25_EXTRA_HEIGHT,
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
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 327 + AX25_EXTRA_HEIGHT).tab(0).children([
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE)).children([
                label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                label_for(id::INPUT_LABEL, t::INPUT_LABEL, id::INPUT).at(12, 44, 355, 13),
                label_for(id::OUTPUT_LABEL, t::OUTPUT_LABEL, id::OUTPUT).at(12, 91, 355, 13),
                label_for(id::MODE_LABEL, t::MODE_LABEL, id::MODE).at(12, 138, 169, 13),
                label_for(id::LEVEL_LABEL, t::LEVEL_LABEL, id::LEVEL).at(198, 138, 169, 13),
                label_for(id::FEC_LABEL, t::FEC_LABEL, id::FEC).at(12, 185, 169, 13),
                label_for(id::PTT_LABEL, t::PTT_LABEL, id::PTT).at(12, 232, 94, 13),
                label_for(id::PTT_PORT_LABEL, t::PTT_PORT_LABEL, id::PTT_PORT)
                    .at(112, 232, 186, 13),
                label_for(id::GPIO_LABEL, t::GPIO_LABEL, id::GPIO).at(304, 232, 63, 13),
                label_for(id::TX_DELAY_LABEL, t::TX_DELAY_LABEL, id::TX_DELAY).at(12, 279, 94, 13),
                label_for(id::PERSIST_LABEL, t::PERSIST_LABEL, id::PERSIST).at(112, 279, 86, 13),
                label_for(id::SLOT_TIME_LABEL, t::SLOT_TIME_LABEL, id::SLOT_TIME)
                    .at(204, 279, 86, 13),
                label_for(id::TX_TAIL_LABEL, t::TX_TAIL_LABEL, id::TX_TAIL).at(296, 279, 80, 13),
                label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 326, 355, 52),
                combo(id::INPUT, ComboStyle::DropDownList).at(12, 63, 355, 21).tab(0),
                combo(id::OUTPUT, ComboStyle::DropDownList).at(12, 110, 355, 21).tab(1),
                combo(id::MODE, ComboStyle::DropDownList).at(12, 157, 169, 21).tab(2),
                edit(id::LEVEL).numbers().at(198, 157, 50, 21).tab(3),
                combo(id::FEC, ComboStyle::DropDownList).at(12, 204, 169, 21).tab(4),
                check(id::FULL_DUPLEX, tr(t::FULL_DUPLEX)).at(198, 206, 169, 17).tab(5),
                combo(id::PTT, ComboStyle::DropDownList).at(12, 251, 94, 21).tab(6),
                combo(id::PTT_PORT, ComboStyle::DropDown).at(112, 251, 186, 21).tab(7),
                edit(id::GPIO).numbers().at(304, 251, 50, 21).tab(8),
                edit(id::TX_DELAY).numbers().at(12, 298, 50, 21).tab(9),
                edit(id::PERSIST).numbers().at(112, 298, 50, 21).tab(10),
                edit(id::SLOT_TIME).numbers().at(204, 298, 50, 21).tab(11),
                edit(id::TX_TAIL).numbers().at(296, 298, 50, 21).tab(12),
            ]),
            super::shared::ax25_page(lang, &AX25_TEXTS),
        ]),
        ok(id::OK, tr(t::OK)).at(234, 338 + AX25_EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(318, 338 + AX25_EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
