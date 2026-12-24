//! The window that reads along a connection of others (not in Paxon 3): the connections heard
//! to choose from and the text of the two stations.

use super::dsl::{combo, ctl, label, window};
use i18n::Language;
use i18n::form::follow as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "follow";
    pub const CONNECTION_LABEL: &str = "connection_label";
    pub const CONNECTION: &str = "connection";
    pub const CONSOLE: &str = "console";
}

/// The form with the texts of `lang`, laid out; the program gives the console its font.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let top = Anchors { left: true, top: true, right: true, bottom: false };
    window(
        id::FORM,
        704,
        330,
        Window {
            caption: tr(t::TITLE),
            border: Border::ResizableToolWindow,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            outer_size: Some((720, 369)),
            key_preview: true,
            active_control: Some(id::CONNECTION.into()),
            ..Default::default()
        },
    )
    .children([
        label(id::CONNECTION_LABEL, tr(t::CONNECTION_LABEL))
            .at(8, 8, 688, 16)
            .focus(id::CONNECTION),
        combo(id::CONNECTION, ComboStyle::DropDownList).at(8, 27, 688, 21).anchors(top).tab(0),
        ctl(id::CONSOLE, Kind::Console(Console::default()))
            .at(8, 56, 688, 266)
            .anchors(Anchors::ALL)
            .font("Paxon", -12)
            .tab(1),
    ])
    .finish(fonts)
}
