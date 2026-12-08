//! The about box.

use i18n::Language;
use i18n::form::info as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "info";
    pub const OUTER_PANEL: &str = "outer_panel";
    pub const INNER_PANEL: &str = "inner_panel";
    pub const LOGO: &str = "logo";
    pub const VERSION: &str = "version";
    pub const COPYRIGHT: &str = "copyright";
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
            key_preview: true,
            ..Default::default()
        }),
        Rect::new(0, 0, 389, 270),
    );
    form.color = color::WINDOW;
    form.mouse_events = true;
    form.child(
        id::OUTER_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, border_width: 2, ..Default::default() }),
        Rect::new(0, 0, 389, 270),
        |c| {
            c.align = Align::Fill;
            c.color = color::WINDOW_TEXT;
            c.tab_order = Some(0);
            c.mouse_events = true;
            c.child(
                id::INNER_PANEL,
                Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
                Rect::new(2, 2, 385, 266),
                |c| {
                    c.align = Align::Fill;
                    c.color = color::WINDOW;
                    c.tab_order = Some(0);
                    c.mouse_events = true;
                    c.child(
                        id::LOGO,
                        Kind::Image(Image { center: true, ..Default::default() }),
                        Rect::new(32, 35, 320, 148),
                        |c| {
                            c.mouse_events = true;
                        },
                    );
                    c.child(
                        id::VERSION,
                        Kind::Label(Label {
                            caption: tr(t::VERSION),
                            align: HAlign::Center,
                            valign: VAlign::Center,
                            transparent: true,
                            accel: false,
                            ..Default::default()
                        }),
                        Rect::new(6, 186, 373, 15),
                        |c| {
                            c.mouse_events = true;
                        },
                    );
                    c.child(
                        id::COPYRIGHT,
                        Kind::Label(Label {
                            caption: tr(t::COPYRIGHT),
                            align: HAlign::Center,
                            valign: VAlign::Center,
                            transparent: true,
                            accel: false,
                            ..Default::default()
                        }),
                        Rect::new(6, 222, 373, 15),
                        |c| {
                            c.mouse_events = true;
                        },
                    );
                },
            );
        },
    );
    form.layout(fonts);
    form
}
