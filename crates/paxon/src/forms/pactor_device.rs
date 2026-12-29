//! The properties of a PACTOR modem of SCS: the connection, the settings of its packet port and of
//! PACTOR, and further hostmode commands. Paxon's own form; the controls it shares with that of a
//! hostmode TNC have the same names, so that both are filled by the same code.

use super::dsl::{cancel, check, combo, ctl, edit, label, ok, tab_page, tabs, window};
use i18n::Language;
use i18n::form::pactor_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "pactor_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const STATUS: &str = "status";
    pub const PORT_LABEL: &str = "port_label";
    pub const BAUD_RATE_LABEL: &str = "baud_rate_label";
    pub const PACKET_RATE_LABEL: &str = "packet_rate_label";
    pub const TX_DELAY_LABEL: &str = "tx_delay_label";
    pub const INIT_LABEL: &str = "init_label";
    pub const DEINIT_LABEL: &str = "deinit_label";
    pub const HINT: &str = "hint";
    pub const PACKET_RATE: &str = "packet_rate";
    pub const TX_DELAY: &str = "tx_delay";
    pub const LISTEN: &str = "listen";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::device_name::*;
    pub use crate::forms::hostmode_device::id::{BAUD_RATE, DEINIT, INIT, PORT};
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let label_for =
        |name: &str, text: i18n::Id, focus: &str| label(name, tr(text)).transparent().focus(focus);
    let memo = |name: &str| {
        let edit = Edit {
            multiline: true,
            scroll_bars: ScrollBars::Both,
            word_wrap: false,
            auto_select: false,
            ..Default::default()
        };
        ctl(name, Kind::Edit(edit))
    };
    window(
        id::FORM,
        403,
        476,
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
            active_control: Some(id::PORT.into()),
            ..Default::default()
        },
    )
    .children([
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 436).tab(0).children([tab_page(
            id::DEVICE_PAGE,
            tr(t::DEVICE_PAGE),
        )
        .children([
            label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, 355, 26),
            label_for(id::PORT_LABEL, t::PORT_LABEL, id::PORT).at(12, 46, 169, 13),
            label_for(id::BAUD_RATE_LABEL, t::BAUD_RATE_LABEL, id::BAUD_RATE).at(198, 46, 169, 13),
            label_for(id::PACKET_RATE_LABEL, t::PACKET_RATE_LABEL, id::PACKET_RATE)
                .at(12, 95, 180, 13),
            label_for(id::TX_DELAY_LABEL, t::TX_DELAY_LABEL, id::TX_DELAY).at(198, 95, 169, 13),
            label_for(id::INIT_LABEL, t::INIT_LABEL, id::INIT).at(12, 172, 169, 13),
            label_for(id::DEINIT_LABEL, t::DEINIT_LABEL, id::DEINIT).at(198, 172, 169, 13),
            label(id::HINT, tr(t::HINT)).transparent().wrap().at(12, 320, 355, 80),
            combo(id::PORT, ComboStyle::DropDown).at(12, 65, 169, 21).tab(0),
            combo(id::BAUD_RATE, ComboStyle::DropDownList).at(198, 65, 73, 21).tab(1),
            combo(id::PACKET_RATE, ComboStyle::DropDownList).at(12, 114, 110, 21).tab(2),
            edit(id::TX_DELAY).numbers().at(198, 114, 50, 21).tab(3),
            check(id::LISTEN, tr(t::LISTEN)).at(12, 144, 355, 17).tab(4),
            memo(id::INIT).at(12, 191, 169, 70).tab(5),
            memo(id::DEINIT).at(198, 191, 169, 70).tab(6),
        ])
        .children(super::shared::device_name(tr(t::NAME_LABEL), (12, 270), 355, 7))]),
        ok(id::OK, tr(t::OK)).at(234, 447, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(318, 447, 79, 23).tab(2).no_tab_stop(),
    ])
    .finish(fonts)
}
