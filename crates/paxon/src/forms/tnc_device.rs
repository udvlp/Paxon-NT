//! The properties of a KISS or 6PACK TNC.

use super::dsl::{cancel, check, combo, ctl, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::tnc_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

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
    /// KISS only: the checksum between computer and TNC.
    pub const CHECKSUM_LABEL: &str = "checksum_label";
    pub const CHECKSUM: &str = "checksum";
    /// Direwolf only: start it when it does not run, the program and its configuration file.
    pub const START_PROGRAM: &str = "start_program";
    pub const PROGRAM_LABEL: &str = "program_label";
    pub const PROGRAM: &str = "program";
    pub const CONFIG_FILE_LABEL: &str = "config_file_label";
    pub const CONFIG_FILE: &str = "config_file";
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
    window(
        id::FORM,
        403,
        335 + AX25_EXTRA_HEIGHT,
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
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 295 + AX25_EXTRA_HEIGHT).tab(0).children([
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE)).children([
                label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                label(id::PORT_LABEL, tr(t::PORT_LABEL))
                    .transparent()
                    .focus(id::PORT)
                    .at(12, 46, 169, 13),
                label(id::BAUD_RATE_LABEL, tr(t::BAUD_RATE_LABEL))
                    .transparent()
                    .focus(id::BAUD_RATE)
                    .at(198, 46, 169, 13),
                label(id::TX_DELAY_LABEL, tr(t::TX_DELAY_LABEL))
                    .transparent()
                    .focus(id::TX_DELAY)
                    .at(12, 95, 94, 13),
                label(id::PERSIST_LABEL, tr(t::PERSIST_LABEL))
                    .transparent()
                    .focus(id::PERSIST)
                    .at(112, 95, 86, 13),
                label(id::SLOT_TIME_LABEL, tr(t::SLOT_TIME_LABEL))
                    .transparent()
                    .focus(id::SLOT_TIME)
                    .at(204, 95, 86, 13),
                label(id::TX_TAIL_LABEL, tr(t::TX_TAIL_LABEL))
                    .transparent()
                    .focus(id::TX_TAIL)
                    .at(296, 95, 80, 13),
                label(id::KISS_PORT_LABEL, tr(t::KISS_PORT_LABEL))
                    .transparent()
                    .focus(id::KISS_PORT)
                    .at(198, 172, 90, 13),
                ctl(id::PORT, Kind::ComboBox(Box::default())).at(12, 65, 169, 21).tab(0),
                ctl(id::BAUD_RATE, Kind::ComboBox(Box::default())).at(198, 65, 100, 21).tab(1),
                edit(id::TX_DELAY).numbers().at(12, 114, 50, 21).tab(2),
                edit(id::PERSIST).numbers().at(112, 114, 50, 21).tab(3),
                edit(id::SLOT_TIME).numbers().at(204, 114, 50, 21).tab(4),
                edit(id::TX_TAIL).numbers().at(296, 114, 50, 21).tab(5),
                check(id::FULL_DUPLEX, tr(t::FULL_DUPLEX)).at(12, 146, 169, 17).tab(6),
                check(id::RTS_CTS, tr(t::RTS_CTS)).at(198, 146, 169, 17).tab(7),
                check(id::SEND_PARAMS, tr(t::SEND_PARAMS)).at(12, 170, 169, 17).tab(8),
                edit(id::KISS_PORT).numbers().at(290, 168, 40, 21).tab(9),
                // KISS only, in the place of what follows for Direwolf
                label(id::CHECKSUM_LABEL, tr(t::CHECKSUM_LABEL))
                    .transparent()
                    .focus(id::CHECKSUM)
                    .at(12, 202, 178, 13),
                combo(id::CHECKSUM, ComboStyle::DropDownList).at(198, 198, 169, 21).tab(10),
                // Direwolf only
                check(id::START_PROGRAM, tr(t::START_PROGRAM))
                    .at(12, 198, 355, 17)
                    .tab(11)
                    .hidden(),
                label(id::PROGRAM_LABEL, tr(t::PROGRAM_LABEL))
                    .transparent()
                    .focus(id::PROGRAM)
                    .at(12, 220, 169, 13)
                    .hidden(),
                label(id::CONFIG_FILE_LABEL, tr(t::CONFIG_FILE_LABEL))
                    .transparent()
                    .focus(id::CONFIG_FILE)
                    .at(198, 220, 169, 13)
                    .hidden(),
                edit(id::PROGRAM).at(12, 236, 169, 21).tab(12).hidden(),
                edit(id::CONFIG_FILE).at(198, 236, 169, 21).tab(13).hidden(),
            ]),
            super::shared::ax25_page(lang, &AX25_TEXTS),
        ]),
        ok(id::OK, tr(t::OK)).at(234, 306 + AX25_EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(318, 306 + AX25_EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
