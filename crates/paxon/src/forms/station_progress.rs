//! The progress of a station database operation.

use super::dsl::{ctl, label, window};
use i18n::Language;
use i18n::form::station_progress as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "station_progress";
    pub const FRAME: &str = "frame";
    pub const MESSAGE: &str = "message";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        285,
        49,
        Window {
            border: Border::None,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .color(color::WINDOW)
    .children([
        ctl(
            id::FRAME,
            Kind::Shape(Shape { fill: Some(color::WINDOW), pen: color::WINDOW_TEXT, pen_width: 2 }),
        )
        .at(0, 0, 285, 49)
        .align(Align::Fill),
        label(id::MESSAGE, tr(t::MESSAGE))
            .text_align(HAlign::Center, VAlign::Top)
            .transparent()
            .at(28, 18, 229, 13),
    ])
    .finish(fonts)
}
