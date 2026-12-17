//! The about box.

use super::dsl::{ctl, label, panel, window};
use i18n::Language;
use i18n::form::info as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "info";
    pub const OUTER_PANEL: &str = "outer_panel";
    pub const INNER_PANEL: &str = "inner_panel";
    pub const LOGO: &str = "logo";
    pub const VERSION: &str = "version";
    pub const COPYRIGHT: &str = "copyright";
}

/// The copyright line in `lang`, up to the year of the newest release.
fn copyright(lang: Language) -> String {
    i18n::format(t::COPYRIGHT.text_in(lang), &[crate::version::COPYRIGHT_YEAR.into()])
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        389,
        270,
        Window {
            border: Border::None,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            key_preview: true,
            // the logo has a white background
            light: true,
            ..Default::default()
        },
    )
    .color(color::WINDOW)
    .mouse_events()
    .children([ctl(
        id::OUTER_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, border_width: 2, ..Default::default() }),
    )
    .at(0, 0, 389, 270)
    .align(Align::Fill)
    .color(color::WINDOW_TEXT)
    .tab(0)
    .mouse_events()
    .children([panel(id::INNER_PANEL, Edge::None)
        .at(2, 2, 385, 266)
        .align(Align::Fill)
        .color(color::WINDOW)
        .tab(0)
        .mouse_events()
        .children([
            ctl(id::LOGO, Kind::Image(Image { center: true, ..Default::default() }))
                .at(32, 35, 320, 148)
                .mouse_events(),
            label(id::VERSION, tr(t::VERSION))
                .text_align(HAlign::Center, VAlign::Center)
                .no_accel()
                .transparent()
                .at(6, 186, 373, 15)
                .mouse_events(),
            label(id::COPYRIGHT, copyright(lang))
                .text_align(HAlign::Center, VAlign::Center)
                .no_accel()
                .transparent()
                .at(6, 222, 373, 15)
                .mouse_events(),
        ])])])
    .finish(fonts)
}
