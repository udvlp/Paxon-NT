//! The properties of a KISS, 6PACK or SRP TNC.

use super::dsl::{B, button, cancel, check, combo, ctl, edit, label, ok, tab_page, tabs, window};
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
    /// KISS only: the TNC tells when a frame has gone out.
    pub const ACK: &str = "ack";
    /// Direwolf only: start it when it does not run, the program and its configuration file.
    pub const START_PROGRAM: &str = "start_program";
    pub const PROGRAM_LABEL: &str = "program_label";
    pub const PROGRAM: &str = "program";
    pub const CONFIG_FILE_LABEL: &str = "config_file_label";
    pub const CONFIG_FILE: &str = "config_file";
    /// KISS and SRP: how the TNC is switched into KISS and out of it.
    pub const KISS_PAGE: &str = "kiss_page";
    pub const TEMPLATE_LABEL: &str = "template_label";
    pub const TEMPLATE: &str = "template";
    pub const DATA_BAND_LABEL: &str = "data_band_label";
    pub const DATA_BAND: &str = "data_band";
    pub const AIR_RATE_LABEL: &str = "air_rate_label";
    pub const AIR_RATE: &str = "air_rate";
    pub const FILL_IN: &str = "fill_in";
    pub const KISS_INIT_LABEL: &str = "kiss_init_label";
    pub const KISS_INIT: &str = "kiss_init";
    pub const KISS_LEAVE: &str = "kiss_leave";
    pub const KISS_EXIT_LABEL: &str = "kiss_exit_label";
    pub const KISS_EXIT: &str = "kiss_exit";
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

/// Lines for the TNC.
fn lines(name: &str) -> B {
    ctl(
        name,
        Kind::Edit(Edit {
            multiline: true,
            scroll_bars: ScrollBars::Vertical,
            word_wrap: false,
            auto_select: false,
            ..Default::default()
        }),
    )
}

/// The page with the lines that switch a KISS or SRP TNC into KISS, a template to fill them in, and
/// how it leaves KISS.
fn kiss_page(lang: Language) -> B {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let text =
        |name: &str, caption, target: &str| label(name, tr(caption)).transparent().focus(target);
    tab_page(id::KISS_PAGE, tr(t::KISS_PAGE)).children([
        text(id::TEMPLATE_LABEL, t::TEMPLATE_LABEL, id::TEMPLATE).at(12, 12, 355, 13),
        combo(id::TEMPLATE, ComboStyle::DropDownList).at(12, 31, 355, 21).tab(0),
        text(id::DATA_BAND_LABEL, t::DATA_BAND_LABEL, id::DATA_BAND).at(12, 64, 118, 13),
        combo(id::DATA_BAND, ComboStyle::DropDownList).at(12, 83, 100, 21).tab(1),
        text(id::AIR_RATE_LABEL, t::AIR_RATE_LABEL, id::AIR_RATE).at(136, 64, 231, 13),
        combo(id::AIR_RATE, ComboStyle::DropDownList).at(136, 83, 100, 21).tab(2),
        button(id::FILL_IN, tr(t::FILL_IN)).at(267, 82, 100, 23).tab(3),
        text(id::KISS_INIT_LABEL, t::KISS_INIT_LABEL, id::KISS_INIT).at(12, 118, 355, 13),
        lines(id::KISS_INIT).at(12, 137, 355, 86).tab(4),
        check(id::KISS_LEAVE, tr(t::KISS_LEAVE)).at(12, 235, 355, 17).tab(5),
        text(id::KISS_EXIT_LABEL, t::KISS_EXIT_LABEL, id::KISS_EXIT).at(12, 264, 355, 13),
        lines(id::KISS_EXIT).at(12, 283, 355, 52).tab(6),
    ])
}

/// The page of the lines without data band and rate on the air, which only the templates of KISS
/// have (SRP): the button stands beside the template, the rest moves up.
pub fn without_radio(form: &mut Control) {
    const UP: i32 = 52;
    for name in [id::DATA_BAND_LABEL, id::DATA_BAND, id::AIR_RATE_LABEL, id::AIR_RATE] {
        if let Some(c) = form.find_mut(name) {
            c.visible = false;
        }
    }
    if let Some(c) = form.find_mut(id::TEMPLATE) {
        c.rect.w = 243;
    }
    for name in [
        id::FILL_IN,
        id::KISS_INIT_LABEL,
        id::KISS_INIT,
        id::KISS_LEAVE,
        id::KISS_EXIT_LABEL,
        id::KISS_EXIT,
    ] {
        if let Some(c) = form.find_mut(name) {
            c.rect.y -= UP;
        }
    }
}

/// The name of the device moves up to `y`, below what the kind of TNC shows of the page.
pub fn place_name(form: &mut Control, y: i32) {
    for (name, y) in [(id::NAME_LABEL, y), (id::NAME, y + 19)] {
        if let Some(c) = form.find_mut(name) {
            c.rect.y = y;
        }
    }
}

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
            tab_page(id::DEVICE_PAGE, tr(t::DEVICE_PAGE))
                .children([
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
                        .at(112, 95, 80, 13),
                    label(id::SLOT_TIME_LABEL, tr(t::SLOT_TIME_LABEL))
                        .transparent()
                        .focus(id::SLOT_TIME)
                        .at(198, 95, 92, 13),
                    label(id::TX_TAIL_LABEL, tr(t::TX_TAIL_LABEL))
                        .transparent()
                        .focus(id::TX_TAIL)
                        .at(296, 95, 80, 13),
                    label(id::KISS_PORT_LABEL, tr(t::KISS_PORT_LABEL))
                        .transparent()
                        .focus(id::KISS_PORT)
                        .at(198, 171, 90, 13),
                    ctl(id::PORT, Kind::ComboBox(Box::default())).at(12, 65, 169, 21).tab(0),
                    ctl(id::BAUD_RATE, Kind::ComboBox(Box::default())).at(198, 65, 100, 21).tab(1),
                    edit(id::TX_DELAY).numbers().at(12, 114, 50, 21).tab(2),
                    edit(id::PERSIST).numbers().at(112, 114, 50, 21).tab(3),
                    edit(id::SLOT_TIME).numbers().at(198, 114, 50, 21).tab(4),
                    edit(id::TX_TAIL).numbers().at(296, 114, 50, 21).tab(5),
                    check(id::FULL_DUPLEX, tr(t::FULL_DUPLEX)).at(12, 146, 169, 17).tab(6),
                    check(id::RTS_CTS, tr(t::RTS_CTS)).at(198, 146, 169, 17).tab(7),
                    check(id::SEND_PARAMS, tr(t::SEND_PARAMS)).at(12, 170, 169, 17).tab(8),
                    edit(id::KISS_PORT).numbers().at(290, 168, 40, 21).tab(9),
                    // KISS only, in the place of what follows for Direwolf
                    label(id::CHECKSUM_LABEL, tr(t::CHECKSUM_LABEL))
                        .transparent()
                        .focus(id::CHECKSUM)
                        .at(12, 201, 178, 13),
                    combo(id::CHECKSUM, ComboStyle::DropDownList).at(198, 198, 169, 21).tab(10),
                    check(id::ACK, tr(t::ACK)).at(12, 230, 355, 17).tab(11),
                    // Direwolf only
                    check(id::START_PROGRAM, tr(t::START_PROGRAM))
                        .at(12, 198, 355, 17)
                        .tab(12)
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
                    edit(id::PROGRAM).at(12, 236, 169, 21).tab(13).hidden(),
                    edit(id::CONFIG_FILE).at(198, 236, 169, 21).tab(14).hidden(),
                ])
                .children(super::shared::device_name(tr(t::NAME_LABEL), (12, 268), 355, 15)),
            kiss_page(lang),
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
