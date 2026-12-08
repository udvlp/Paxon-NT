//! The settings page of the remote commands.

use i18n::Language;
use i18n::form::remote_settings as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, Rgb};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "remote_settings";
    pub const DATABASE_PANEL: &str = "database_panel";
    pub const DATABASE_LINK: &str = "database_link";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window { caption: tr(t::TITLE), ..Default::default() }),
        Rect::new(0, 0, 443, 281),
    );
    form.child(
        id::DATABASE_PANEL,
        Kind::Panel(Panel {
            outer_edge: Edge::Sunken,
            inner_edge: Edge::Raised,
            ..Default::default()
        }),
        Rect::new(6, 244, 431, 25),
        |c| {
            c.anchors = Anchors { left: true, top: false, right: true, bottom: true };
            c.color = Rgb::new(255, 255, 225);
            c.tab_order = Some(0);
            c.child(
                id::DATABASE_LINK,
                Kind::Label(Label {
                    caption: tr(t::DATABASE_LINK),
                    transparent: true,
                    own_color: true,
                    clickable: true,
                    ..Default::default()
                }),
                Rect::new(12, 6, 351, 13),
                |c| {
                    c.font.color = Rgb::new(0, 0, 128);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
