//! The progress of a station database operation.

use i18n::Language;
use i18n::form::station_progress as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "station_progress";
    pub const FRAME: &str = "frame";
    pub const MESSAGE: &str = "message";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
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
        Rect::new(0, 0, 285, 49),
    );
    form.color = color::WINDOW;
    form.child(
        id::FRAME,
        Kind::Shape(Shape { fill: Some(color::WINDOW), pen: color::WINDOW_TEXT, pen_width: 2 }),
        Rect::new(0, 0, 285, 49),
        |c| {
            c.align = Align::Fill;
        },
    );
    form.child(
        id::MESSAGE,
        Kind::Label(Label {
            caption: tr(t::MESSAGE),
            align: HAlign::Center,
            transparent: true,
            ..Default::default()
        }),
        Rect::new(28, 18, 229, 13),
        |_| {},
    );
    form.layout(fonts);
    form
}
