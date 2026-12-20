//! The dialog that picks the kind of a new device.

use super::dsl::{cancel, ctl, ok, window};
use i18n::Language;
use i18n::form::add_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "add_device";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const KINDS: &str = "kinds";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        175,
        // Paxon 3: 127, a list of 91 for six kinds; room for twelve (ten kinds on Linux, two
        // spare): 12 * 15 + 4, a little more so that rounding at 125 % and 150 % leaves no
        // scroll bar; below the buttons as much room as above them
        227,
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
            ..Default::default()
        },
    )
    .children([
        ok(id::OK, tr(t::OK)).at(6, 199, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(90, 199, 79, 23).tab(2).no_tab_stop(),
        ctl(
            id::KINDS,
            Kind::ListBox(ListBox {
                extended_select: false,
                item_height: 15,
                owner_draw: true,
                double_click_events: true,
                ..Default::default()
            }),
        )
        .at(6, 6, 165, 188)
        .tab(0),
    ])
    .finish(fonts)
}
