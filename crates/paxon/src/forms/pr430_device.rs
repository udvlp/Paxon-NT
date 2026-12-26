//! The properties of a PR430 transceiver: the serial port, channel access and what to set on
//! the transceiver (frequency, shift, mode, power). Paxon's own form; the Delphi version drove
//! the PR430 only through FlexNet. Laid out as the TNC form.

use super::dsl::{cancel, combo, ctl, edit, label, ok, tab_page, tabs, window};
use super::shared::AX25_EXTRA_HEIGHT;
use i18n::Language;
use i18n::form::pr430_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "pr430_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const PORT_LABEL: &str = "port_label";
    pub const FREQUENCY_LABEL: &str = "frequency_label";
    pub const TX_DELAY_LABEL: &str = "tx_delay_label";
    pub const PERSIST_LABEL: &str = "persist_label";
    pub const SLOT_TIME_LABEL: &str = "slot_time_label";
    pub const SHIFT_LABEL: &str = "shift_label";
    pub const MODE_LABEL: &str = "mode_label";
    pub const POWER_LABEL: &str = "power_label";
    pub const HINT: &str = "hint";
    pub const PORT: &str = "port";
    pub const FREQUENCY: &str = "frequency";
    pub const TX_DELAY: &str = "tx_delay";
    pub const PERSIST: &str = "persist";
    pub const SLOT_TIME: &str = "slot_time";
    pub const SHIFT: &str = "shift";
    pub const MODE: &str = "mode";
    pub const POWER: &str = "power";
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
                    label_for(id::FREQUENCY_LABEL, t::FREQUENCY_LABEL, id::FREQUENCY)
                        .at(198, 46, 169, 13),
                    label_for(id::TX_DELAY_LABEL, t::TX_DELAY_LABEL, id::TX_DELAY)
                        .at(12, 95, 94, 13),
                    label_for(id::PERSIST_LABEL, t::PERSIST_LABEL, id::PERSIST).at(112, 95, 80, 13),
                    label_for(id::SLOT_TIME_LABEL, t::SLOT_TIME_LABEL, id::SLOT_TIME)
                        .at(198, 95, 92, 13),
                    label_for(id::SHIFT_LABEL, t::SHIFT_LABEL, id::SHIFT).at(12, 146, 125, 13),
                    label_for(id::MODE_LABEL, t::MODE_LABEL, id::MODE).at(140, 146, 85, 13),
                    label_for(id::POWER_LABEL, t::POWER_LABEL, id::POWER).at(229, 146, 85, 13),
                    label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 248, 355, 49),
                    ctl(id::PORT, Kind::ComboBox(Box::default())).at(12, 65, 169, 21).tab(0),
                    edit(id::FREQUENCY).at(198, 65, 100, 21).tab(1),
                    edit(id::TX_DELAY).numbers().at(12, 114, 50, 21).tab(2),
                    edit(id::PERSIST).numbers().at(112, 114, 50, 21).tab(3),
                    edit(id::SLOT_TIME).numbers().at(198, 114, 50, 21).tab(4),
                    combo(id::SHIFT, ComboStyle::DropDownList).at(12, 165, 77, 21).tab(5),
                    combo(id::MODE, ComboStyle::DropDownList).at(140, 165, 85, 21).tab(6),
                    combo(id::POWER, ComboStyle::DropDownList).at(229, 165, 85, 21).tab(7),
                ])
                .children(super::shared::device_name(tr(t::NAME_LABEL), (12, 195), 355, 8)),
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
