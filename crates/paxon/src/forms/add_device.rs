//! The dialog that picks the kind of a new device, with what each kind is for and needs.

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
    pub const ABOUT: &str = "about";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        473,
        // room for eighteen kinds (all there are on Windows, and an extension): 18 * 15 + 4, a
        // little more so that rounding at 125 % and 150 % leaves no scroll bar; below the buttons
        // as much room as above them
        319,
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
        ok(id::OK, tr(t::OK)).at(302, 290, 80, 23).tab(2),
        cancel(id::CANCEL, tr(t::CANCEL)).at(387, 290, 80, 23).tab(3).no_tab_stop(),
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
        .at(6, 6, 165, 278)
        .tab(0),
        // what the kind selected is for and what it needs; that of an extension can be longer
        ctl(
            id::ABOUT,
            Kind::Edit(Edit {
                multiline: true,
                scroll_bars: ScrollBars::Vertical,
                hide_scroll_bars: true,
                want_returns: false,
                read_only: true,
                auto_select: false,
                ..Default::default()
            }),
        )
        .at(177, 6, 290, 278)
        .tab(1),
    ])
    .finish(fonts)
}
