//! A memory of the transceivers (View › Transceiver): its name, what is set on the transceiver
//! and the station to connect to there (not in Paxon 3).

use super::dsl::{cancel, combo, edit, label, ok, window};
use i18n::Language;
use i18n::form::radio_memory as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "radio_memory";
    pub const NAME_LABEL: &str = "name_label";
    pub const NAME: &str = "name";
    pub const FREQUENCY_LABEL: &str = "frequency_label";
    pub const FREQUENCY: &str = "frequency";
    pub const SHIFT_LABEL: &str = "shift_label";
    pub const SHIFT: &str = "shift";
    pub const MODE_LABEL: &str = "mode_label";
    pub const MODE: &str = "mode";
    pub const POWER_LABEL: &str = "power_label";
    pub const POWER: &str = "power";
    pub const STATION_LABEL: &str = "station_label";
    pub const STATION: &str = "station";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let label_for = |name: &str, text: i18n::Id, focus: &str| label(name, tr(text)).focus(focus);
    window(
        id::FORM,
        380,
        252,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            active_control: Some(id::NAME.into()),
            ..Default::default()
        },
    )
    .children([
        label_for(id::NAME_LABEL, t::NAME_LABEL, id::NAME).at(8, 10, 364, 13),
        edit(id::NAME).at(8, 29, 364, 21).tab(0),
        label_for(id::FREQUENCY_LABEL, t::FREQUENCY_LABEL, id::FREQUENCY).at(8, 62, 166, 13),
        edit(id::FREQUENCY).at(8, 81, 80, 21).tab(1),
        label_for(id::SHIFT_LABEL, t::SHIFT_LABEL, id::SHIFT).at(190, 62, 182, 13),
        combo(id::SHIFT, ComboStyle::DropDownList).at(190, 81, 80, 21).tab(2),
        label_for(id::MODE_LABEL, t::MODE_LABEL, id::MODE).at(8, 114, 166, 13),
        combo(id::MODE, ComboStyle::DropDownList).at(8, 133, 120, 21).tab(3),
        label_for(id::POWER_LABEL, t::POWER_LABEL, id::POWER).at(190, 114, 182, 13),
        combo(id::POWER, ComboStyle::DropDownList).at(190, 133, 120, 21).tab(4),
        label_for(id::STATION_LABEL, t::STATION_LABEL, id::STATION).at(8, 166, 364, 13),
        edit(id::STATION).at(8, 185, 364, 21).tab(5),
        ok(id::OK, tr(t::OK)).at(208, 221, 79, 23).tab(6),
        cancel(id::CANCEL, tr(t::CANCEL)).at(293, 221, 79, 23).tab(7),
    ])
    .finish(fonts)
}
