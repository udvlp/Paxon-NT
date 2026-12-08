//! The window shown while the program starts.

use i18n::Language;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, color};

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
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            border: Border::None,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            stay_on_top: true,
            ..Default::default()
        }),
        Rect::new(0, 0, 389, 221),
    );
    form.color = color::WINDOW;
    form.child(
        id::CLIENT,
        Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
        Rect::new(0, 0, 389, 221),
        |c| {
            c.align = Align::Fill;
            c.tab_order = Some(0);
            c.child(
                id::FRAME,
                Kind::Shape(Shape { fill: None, pen: color::WINDOW_TEXT, pen_width: 2 }),
                Rect::new(0, 0, 389, 221),
                |c| {
                    c.align = Align::Fill;
                },
            );
            c.child(
                id::IMAGE,
                Kind::Image(Image { center: true, ..Default::default() }),
                Rect::new(2, 2, 385, 217),
                |_| {},
            );
            c.child(
                id::STATUS,
                Kind::Label(Label {
                    caption: "-".into(),
                    transparent: true,
                    accel: false,
                    ..Default::default()
                }),
                Rect::new(10, 201, 271, 13),
                |_| {},
            );
            c.child(
                id::VERSION,
                Kind::Label(Label {
                    caption: "-".into(),
                    align: HAlign::Right,
                    transparent: true,
                    accel: false,
                    ..Default::default()
                }),
                Rect::new(58, 201, 318, 13),
                |_| {},
            );
            c.child(
                id::NOT_FOR_DISTRIBUTION,
                Kind::Label(Label {
                    align: HAlign::Center,
                    transparent: true,
                    accel: false,
                    ..Default::default()
                }),
                Rect::new(59, 174, 271, 13),
                |_| {},
            );
        },
    );
    form.layout(fonts);
    form
}
