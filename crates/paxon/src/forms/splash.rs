//! The window shown while the program starts.

use super::dsl::{ctl, label, panel, window};
use i18n::Language;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "splash";
    pub const CLIENT: &str = "client";
    pub const FRAME: &str = "frame";
    pub const IMAGE: &str = "image";
    pub const STATUS: &str = "status";
    pub const VERSION: &str = "version";
    pub const NOT_FOR_DISTRIBUTION: &str = "not_for_distribution";
}

/// The form with the texts of `lang`, laid out.
pub fn build(_lang: Language, fonts: &Fonts) -> Control {
    window(
        id::FORM,
        389,
        221,
        Window {
            border: Border::None,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            stay_on_top: true,
            // the logo has a white background
            light: true,
            ..Default::default()
        },
    )
    .color(color::WINDOW)
    .children([panel(id::CLIENT, Edge::None)
        .at(0, 0, 389, 221)
        .align(Align::Fill)
        .tab(0)
        .children([
            ctl(
                id::FRAME,
                Kind::Shape(Shape { fill: None, pen: color::WINDOW_TEXT, pen_width: 2 }),
            )
            .at(0, 0, 389, 221)
            .align(Align::Fill),
            ctl(id::IMAGE, Kind::Image(Image { center: true, ..Default::default() }))
                .at(2, 2, 385, 217),
            label(id::STATUS, "-".into()).no_accel().transparent().at(10, 201, 271, 13),
            label(id::VERSION, "-".into())
                .text_align(HAlign::Right, VAlign::Top)
                .no_accel()
                .transparent()
                .at(58, 201, 318, 13),
            ctl(
                id::NOT_FOR_DISTRIBUTION,
                Kind::Label(Label {
                    align: HAlign::Center,
                    transparent: true,
                    accel: false,
                    ..Default::default()
                }),
            )
            .at(59, 174, 271, 13),
        ])])
    .finish(fonts)
}
