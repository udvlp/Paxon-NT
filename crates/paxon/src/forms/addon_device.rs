//! The properties of a modem that is an extension: what it lets set, the sound devices,
//! the transmit level, how the transmitter is keyed. Laid out as the form of the soundmodem, with
//! its names for the controls both have.

use super::dsl::{cancel, check, combo, ctl, edit, label, ok, tab_page, tabs, window};
use super::soundmodem_device::{Rows, signal_page};
use i18n::Language;
use i18n::form::addon_device as t;
use i18n::form::soundmodem_device as common;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// The controls of a setting.
macro_rules! setting {
    ($n:literal) => {
        Setting {
            label: concat!("setting_label_", $n),
            choice: concat!("setting_choice_", $n),
            edit: concat!("setting_edit_", $n),
            switch: concat!("setting_switch_", $n),
        }
    };
}

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "addon_device";
    pub const ADDON_PAGE: &str = "addon_page";
    /// What the extension says of itself, or why it cannot be used.
    pub const TEXT: &str = "text";
    /// The hints of what is chosen.
    pub const ADDON_HINT: &str = "addon_hint";
    /// The settings of the extension: the label and the controls of each, of which one shows.
    pub const SETTINGS: [Setting; paxon_addon::description::MAX_SETTINGS] =
        [setting!("0"), setting!("1"), setting!("2"), setting!("3"), setting!("4"), setting!("5")];

    #[derive(Clone, Copy)]
    pub struct Setting {
        pub label: &'static str,
        pub choice: &'static str,
        pub edit: &'static str,
        pub switch: &'static str,
    }
    pub use crate::forms::device_name::*;
    pub use crate::forms::soundmodem_device::id::{
        CANCEL, CIV_ADDRESS, CIV_ADDRESS_LABEL, CIV_BAUD, CIV_BAUD_LABEL, CIV_OWN, CIV_OWN_LABEL,
        DEVICE_PAGE, GPIO, GPIO_LABEL, INPUT, INPUT_CHANNEL, INPUT_CHANNEL_LABEL, INPUT_LABEL,
        LEVEL, LEVEL_LABEL, OK, OUTPUT, OUTPUT_CHANNEL, OUTPUT_CHANNEL_LABEL, OUTPUT_LABEL, PAGES,
        PTT, PTT_LABEL, PTT_PORT, PTT_PORT_LABEL, SIGNAL_PAGE, STATUS,
    };
}

/// The controls of the setting `i`, two beside each other.
fn setting(i: i32, s: &id::Setting) -> [super::dsl::B; 4] {
    let (x, y) = (12 + 181 * (i % 2), 76 + 48 * (i / 2));
    let caption = String::new;
    [
        label(s.label, caption())
            .transparent()
            .focus(s.choice)
            .no_accel()
            .at(x, y, 174, 13)
            .hidden(),
        combo(s.choice, ComboStyle::DropDownList).at(x, y + 19, 174, 21).hidden().tab(i * 3),
        edit(s.edit).at(x, y + 19, 174, 21).hidden().tab(i * 3 + 1),
        check(s.switch, caption()).at(x, y + 21, 174, 17).hidden().tab(i * 3 + 2),
    ]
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
        420,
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
        tabs(id::PAGES, id::ADDON_PAGE).at(6, 6, 391, 380).tab(0).children([
            tab_page(id::ADDON_PAGE, tr(t::PAGE))
                .children([
                    label(id::TEXT, String::new())
                        .transparent()
                        .wrap()
                        .no_accel()
                        .at(12, 12, 355, 52),
                    label(id::ADDON_HINT, String::new())
                        .transparent()
                        .wrap()
                        .no_accel()
                        .at(12, 224, 355, 117),
                ])
                .children(id::SETTINGS.iter().enumerate().flat_map(|(i, s)| setting(i as i32, s))),
            tab_page(id::DEVICE_PAGE, tr(common::DEVICE_PAGE))
                .children([
                    label(id::STATUS, tr(common::STATUS)).transparent().wrap().at(12, 12, 355, 26),
                    label_for(id::INPUT_LABEL, common::INPUT_LABEL, id::INPUT).at(12, 44, 261, 13),
                    label_for(id::INPUT_CHANNEL_LABEL, common::CHANNEL_LABEL, id::INPUT_CHANNEL)
                        .at(279, 44, 88, 13),
                    label_for(id::OUTPUT_LABEL, common::OUTPUT_LABEL, id::OUTPUT)
                        .at(12, 91, 261, 13),
                    label_for(id::OUTPUT_CHANNEL_LABEL, common::CHANNEL_LABEL, id::OUTPUT_CHANNEL)
                        .at(279, 91, 88, 13),
                    label_for(id::LEVEL_LABEL, common::LEVEL_LABEL, id::LEVEL).at(12, 138, 261, 13),
                    label_for(id::PTT_LABEL, common::PTT_LABEL, id::PTT).at(12, 185, 94, 13),
                    label_for(id::PTT_PORT_LABEL, common::PTT_PORT_LABEL, id::PTT_PORT)
                        .at(112, 185, 186, 13),
                    label_for(id::GPIO_LABEL, common::GPIO_LABEL, id::GPIO).at(304, 185, 63, 13),
                    // while the PTT goes over CI-V
                    label_for(id::CIV_ADDRESS_LABEL, common::CIV_ADDRESS_LABEL, id::CIV_ADDRESS)
                        .at(12, 232, 114, 13)
                        .hidden(),
                    label_for(id::CIV_OWN_LABEL, common::CIV_OWN_LABEL, id::CIV_OWN)
                        .at(132, 232, 126, 13)
                        .hidden(),
                    label_for(id::CIV_BAUD_LABEL, common::CIV_BAUD_LABEL, id::CIV_BAUD)
                        .at(264, 232, 103, 13)
                        .hidden(),
                    hex(id::CIV_ADDRESS).at(12, 251, 50, 21).tab(9),
                    hex(id::CIV_OWN).at(132, 251, 50, 21).tab(10),
                    combo(id::CIV_BAUD, ComboStyle::DropDownList)
                        .at(264, 251, 90, 21)
                        .hidden()
                        .tab(11),
                    combo(id::INPUT, ComboStyle::DropDownList).at(12, 63, 261, 21).tab(0),
                    combo(id::INPUT_CHANNEL, ComboStyle::DropDownList).at(279, 63, 88, 21).tab(1),
                    combo(id::OUTPUT, ComboStyle::DropDownList).at(12, 110, 261, 21).tab(2),
                    combo(id::OUTPUT_CHANNEL, ComboStyle::DropDownList).at(279, 110, 88, 21).tab(3),
                    edit(id::LEVEL).numbers().at(12, 157, 50, 21).tab(5),
                    combo(id::PTT, ComboStyle::DropDownList).at(12, 204, 94, 21).tab(6),
                    combo(id::PTT_PORT, ComboStyle::DropDown).at(112, 204, 186, 21).tab(7),
                    edit(id::GPIO).numbers().at(304, 204, 50, 21).tab(8),
                ])
                .children(super::shared::device_name(tr(common::NAME_LABEL), (12, 302), 355, 12)),
            signal_page(lang, t::SIGNAL_HINT, Rows::Few),
        ]),
        ok(id::OK, tr(common::OK)).at(234, 391, 79, 23).tab(1),
        cancel(id::CANCEL, tr(common::CANCEL)).at(318, 391, 79, 23).tab(2).no_tab_stop(),
    ])
    .finish(fonts)
}
