//! The properties of an IPKISS device: the address of the radio port of the TNC as with AXUDP,
//! its parameters as with KISS, in the words of both.

use super::axudp_device::AX25_TEXTS;
use super::dsl::{cancel, check, combo, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::axudp_device as axudp;
use i18n::form::ipkiss_device as t;
use i18n::form::tnc_device as tnc;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "ipkiss_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const HOST_LABEL: &str = "host_label";
    pub const HOST: &str = "host";
    /// AXUDP or AXIP; the ports are for AXUDP only.
    pub const TRANSPORT_LABEL: &str = "transport_label";
    pub const TRANSPORT: &str = "transport";
    pub const REMOTE_PORT_LABEL: &str = "remote_port_label";
    pub const REMOTE_PORT: &str = "remote_port";
    pub const LOCAL_PORT_LABEL: &str = "local_port_label";
    pub const LOCAL_PORT: &str = "local_port";
    pub const TX_DELAY_LABEL: &str = "tx_delay_label";
    pub const TX_DELAY: &str = "tx_delay";
    pub const PERSIST_LABEL: &str = "persist_label";
    pub const PERSIST: &str = "persist";
    pub const SLOT_TIME_LABEL: &str = "slot_time_label";
    pub const SLOT_TIME: &str = "slot_time";
    pub const TX_TAIL_LABEL: &str = "tx_tail_label";
    pub const TX_TAIL: &str = "tx_tail";
    pub const FULL_DUPLEX: &str = "full_duplex";
    pub const CRC: &str = "crc";
    pub const HINT: &str = "hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::ax25_page::*;
    pub use crate::forms::device_name::*;
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let text =
        |name: &str, caption, target: &str| label(name, tr(caption)).transparent().focus(target);
    window(
        id::FORM,
        403,
        391 + AX25_EXTRA_HEIGHT,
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
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 351 + AX25_EXTRA_HEIGHT).tab(0).children([
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE))
                .children([
                    label(id::STATUS, tr(axudp::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                    text(id::HOST_LABEL, t::HOST_LABEL, id::HOST).at(12, 46, 355, 13),
                    edit(id::HOST).at(12, 65, 355, 21).tab(0),
                    text(id::TRANSPORT_LABEL, t::TRANSPORT_LABEL, id::TRANSPORT).at(12, 95, 94, 13),
                    text(id::REMOTE_PORT_LABEL, t::REMOTE_PORT_LABEL, id::REMOTE_PORT)
                        .at(112, 95, 134, 13),
                    text(id::LOCAL_PORT_LABEL, axudp::LOCAL_PORT_LABEL, id::LOCAL_PORT)
                        .at(252, 95, 115, 13),
                    combo(id::TRANSPORT, ComboStyle::DropDownList).at(12, 114, 80, 21).tab(1),
                    edit(id::REMOTE_PORT).numbers().at(112, 114, 80, 21).tab(2),
                    edit(id::LOCAL_PORT).numbers().at(252, 114, 80, 21).tab(3),
                    text(id::TX_DELAY_LABEL, tnc::TX_DELAY_LABEL, id::TX_DELAY).at(12, 144, 94, 13),
                    text(id::PERSIST_LABEL, tnc::PERSIST_LABEL, id::PERSIST).at(112, 144, 80, 13),
                    text(id::SLOT_TIME_LABEL, tnc::SLOT_TIME_LABEL, id::SLOT_TIME)
                        .at(198, 144, 92, 13),
                    text(id::TX_TAIL_LABEL, tnc::TX_TAIL_LABEL, id::TX_TAIL).at(296, 144, 80, 13),
                    edit(id::TX_DELAY).numbers().at(12, 163, 50, 21).tab(4),
                    edit(id::PERSIST).numbers().at(112, 163, 50, 21).tab(5),
                    edit(id::SLOT_TIME).numbers().at(198, 163, 50, 21).tab(6),
                    edit(id::TX_TAIL).numbers().at(296, 163, 50, 21).tab(7),
                    check(id::FULL_DUPLEX, tr(tnc::FULL_DUPLEX)).at(12, 195, 355, 17).tab(8),
                    check(id::CRC, tr(t::CRC)).at(12, 219, 355, 17).tab(9),
                    label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 298, 355, 96),
                ])
                .children(super::shared::device_name(tr(t::NAME_LABEL), (12, 245), 355, 10)),
            super::shared::ax25_page(lang, &AX25_TEXTS),
        ]),
        ok(id::OK, tr(axudp::OK)).at(234, 362 + AX25_EXTRA_HEIGHT, 79, 23).tab(1),
        cancel(id::CANCEL, tr(axudp::CANCEL))
            .at(318, 362 + AX25_EXTRA_HEIGHT, 79, 23)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
