//! The properties of a TNC7multi in its FlexNet mode: the serial port, channel access and the
//! settings of its modem. Paxon's own form, laid out as the one of the PR430; the names TxFIR and
//! RxMuteD are those of the TNC and its driver.

use super::dsl::{cancel, check, combo, ctl, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::tnc7multi_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "tnc7multi_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const PORT_LABEL: &str = "port_label";
    pub const BAUD_RATE_LABEL: &str = "baud_rate_label";
    pub const RATE_LABEL: &str = "rate_label";
    pub const MODULATION_LABEL: &str = "modulation_label";
    pub const TX_FILTER_LABEL: &str = "tx_filter_label";
    pub const TX_DELAY_LABEL: &str = "tx_delay_label";
    pub const PERSIST_LABEL: &str = "persist_label";
    pub const SLOT_TIME_LABEL: &str = "slot_time_label";
    pub const MUTE_LABEL: &str = "mute_label";
    pub const HINT: &str = "hint";
    pub const PORT: &str = "port";
    pub const BAUD_RATE: &str = "baud_rate";
    pub const RATE: &str = "rate";
    pub const MODULATION: &str = "modulation";
    pub const TX_FILTER: &str = "tx_filter";
    pub const TX_DELAY: &str = "tx_delay";
    pub const PERSIST: &str = "persist";
    pub const SLOT_TIME: &str = "slot_time";
    pub const MUTE: &str = "mute";
    pub const FULL_DUPLEX: &str = "full_duplex";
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

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let label_for =
        |name: &str, text: i18n::Id, focus: &str| label(name, tr(text)).transparent().focus(focus);
    window(
        id::FORM,
        403,
        338 + AX25_EXTRA_HEIGHT,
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
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 298 + AX25_EXTRA_HEIGHT).tab(0).children([
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE))
                .children([
                    label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                    label_for(id::PORT_LABEL, t::PORT_LABEL, id::PORT).at(12, 46, 169, 13),
                    label_for(id::BAUD_RATE_LABEL, t::BAUD_RATE_LABEL, id::BAUD_RATE)
                        .at(198, 46, 169, 13),
                    label_for(id::RATE_LABEL, t::RATE_LABEL, id::RATE).at(12, 95, 134, 13),
                    label_for(id::MODULATION_LABEL, t::MODULATION_LABEL, id::MODULATION)
                        .at(152, 95, 116, 13),
                    label_for(id::TX_FILTER_LABEL, t::TX_FILTER_LABEL, id::TX_FILTER)
                        .at(274, 95, 93, 13),
                    label_for(id::TX_DELAY_LABEL, t::TX_DELAY_LABEL, id::TX_DELAY)
                        .at(12, 144, 134, 13),
                    label_for(id::PERSIST_LABEL, t::PERSIST_LABEL, id::PERSIST)
                        .at(152, 144, 116, 13),
                    label_for(id::SLOT_TIME_LABEL, t::SLOT_TIME_LABEL, id::SLOT_TIME)
                        .at(274, 144, 93, 13),
                    label_for(id::MUTE_LABEL, t::MUTE_LABEL, id::MUTE).at(12, 193, 134, 13),
                    label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 296, 355, 49),
                    ctl(id::PORT, Kind::ComboBox(Box::default())).at(12, 65, 169, 21).tab(0),
                    ctl(id::BAUD_RATE, Kind::ComboBox(Box::default())).at(198, 65, 85, 21).tab(1),
                    combo(id::RATE, ComboStyle::DropDownList).at(12, 114, 85, 21).tab(2),
                    edit(id::MODULATION).numbers().at(152, 114, 50, 21).tab(3),
                    edit(id::TX_FILTER).numbers().at(274, 114, 50, 21).tab(4),
                    edit(id::TX_DELAY).numbers().at(12, 163, 50, 21).tab(5),
                    edit(id::PERSIST).numbers().at(152, 163, 50, 21).tab(6),
                    edit(id::SLOT_TIME).numbers().at(274, 163, 50, 21).tab(7),
                    edit(id::MUTE).numbers().at(12, 212, 50, 21).tab(8),
                    check(id::FULL_DUPLEX, tr(t::FULL_DUPLEX)).at(152, 214, 215, 17).tab(9),
                ])
                .children(super::shared::device_name(tr(t::NAME_LABEL), (12, 243), 355, 10)),
            super::shared::ax25_page(lang, &AX25_TEXTS),
        ]),
        ok(id::OK, tr(t::OK)).at(234, 309 + AX25_EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(318, 309 + AX25_EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
