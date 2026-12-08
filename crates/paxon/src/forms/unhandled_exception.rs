//! The report of an unexpected error.

use i18n::Language;
use i18n::form::unhandled_exception as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "unhandled_exception";
    pub const IGNORE: &str = "ignore";
    pub const QUIT: &str = "quit";
    pub const MESSAGE_PANEL: &str = "message_panel";
    pub const INTRO: &str = "intro";
    pub const ERROR: &str = "error";
    pub const ADVICE: &str = "advice";
    pub const COPY: &str = "copy";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            placement: Placement::CenterOnMain,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            min_width: 393,
            min_height: 253,
            ..Default::default()
        }),
        Rect::new(0, 0, 385, 226),
    );
    form.child(
        id::IGNORE,
        Kind::Button(Button { caption: tr(t::IGNORE), ..Default::default() }),
        Rect::new(6, 198, 151, 23),
        |c| {
            c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
            c.tab_order = Some(1);
        },
    );
    form.child(
        id::QUIT,
        Kind::Button(Button {
            caption: tr(t::QUIT),
            default: true,
            cancel: true,
            ..Default::default()
        }),
        Rect::new(162, 198, 217, 23),
        |c| {
            c.anchors = Anchors { left: true, top: false, right: true, bottom: true };
            c.font.bold = true;
            c.tab_order = Some(0);
        },
    );
    form.child(
        id::MESSAGE_PANEL,
        Kind::Panel(Panel {
            outer_edge: Edge::Sunken,
            inner_edge: Edge::Raised,
            ..Default::default()
        }),
        Rect::new(6, 6, 373, 187),
        |c| {
            c.anchors = Anchors::ALL;
            c.color = color::WINDOW;
            c.tab_order = Some(2);
            c.child(
                id::INTRO,
                Kind::Label(Label { caption: tr(t::INTRO), ..Default::default() }),
                Rect::new(12, 12, 349, 13),
                |_| {},
            );
            c.child(
                id::ERROR,
                Kind::Label(Label {
                    caption: "-".into(),
                    align: HAlign::Center,
                    valign: VAlign::Center,
                    word_wrap: true,
                    ..Default::default()
                }),
                Rect::new(12, 30, 349, 73),
                |c| {
                    c.anchors = Anchors::ALL;
                    c.font.bold = true;
                },
            );
            c.child(
                id::ADVICE,
                Kind::Label(Label {
                    caption: tr(t::ADVICE),
                    word_wrap: true,
                    ..Default::default()
                }),
                Rect::new(12, 108, 349, 49),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: true, bottom: true };
                },
            );
            c.child(
                id::COPY,
                Kind::Button(Button { caption: tr(t::COPY), ..Default::default() }),
                Rect::new(59, 156, 256, 21),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: true, bottom: true };
                    c.tab_order = Some(0);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
