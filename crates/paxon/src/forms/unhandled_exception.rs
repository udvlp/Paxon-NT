//! The report of an unexpected error.

use super::dsl::{anchor, button, ctl, label, panel, window};
use i18n::Language;
use i18n::form::unhandled_exception as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, color};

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
    window(
        id::FORM,
        385,
        226,
        Window {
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
        },
    )
    .children([
        button(id::IGNORE, tr(t::IGNORE)).at(6, 198, 151, 23).anchors(anchor::LEFT_BOTTOM).tab(1),
        ctl(
            id::QUIT,
            Kind::Button(Button {
                caption: tr(t::QUIT),
                default: true,
                cancel: true,
                ..Default::default()
            }),
        )
        .at(162, 198, 217, 23)
        .anchors(anchor::LEFT_RIGHT_BOTTOM)
        .bold()
        .tab(0),
        panel(id::MESSAGE_PANEL, Edge::Sunken)
            .inner(Edge::Raised)
            .at(6, 6, 373, 187)
            .anchors(Anchors::ALL)
            .color(color::WINDOW)
            .tab(2)
            .children([
                label(id::INTRO, tr(t::INTRO)).at(12, 12, 349, 13),
                label(id::ERROR, "-".into())
                    .text_align(HAlign::Center, VAlign::Center)
                    .wrap()
                    .at(12, 30, 349, 73)
                    .anchors(Anchors::ALL)
                    .bold(),
                label(id::ADVICE, tr(t::ADVICE))
                    .wrap()
                    .at(12, 108, 349, 49)
                    .anchors(anchor::LEFT_RIGHT_BOTTOM),
                button(id::COPY, tr(t::COPY))
                    .at(59, 156, 256, 21)
                    .anchors(anchor::LEFT_RIGHT_BOTTOM)
                    .tab(0),
            ]),
    ])
    .finish(fonts)
}
