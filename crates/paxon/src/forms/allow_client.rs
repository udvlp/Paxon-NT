//! The core switcher, Reachable from other computers › Allow a computer: its name, then its
//! access line as a QR code to scan and as text to copy, in one step.

use super::dsl::{B, button, cancel, ctl, edit, label, window};
use i18n::Language;
use i18n::form::allow_client as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "allow_client";
    pub const NAME_LABEL: &str = "name_label";
    pub const NAME: &str = "name";
    pub const ALLOW: &str = "allow";
    pub const IMAGE: &str = "image";
    pub const NOTE: &str = "note";
    pub const LINE: &str = "line";
    pub const COPY: &str = "copy";
    pub const CLOSE: &str = "close";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        280,
        476,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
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
    .children(controls(lang))
    .finish(fonts)
}

/// The picture before there is a code: white, as the code's quiet zone.
pub fn blank() -> std::sync::Arc<widgets::images::Picture> {
    let white = Some(widgets::color::Rgb::new(255, 255, 255));
    std::sync::Arc::new(widgets::glyph::Glyph { width: 1, height: 1, pixels: vec![white] }.into())
}

fn controls(lang: Language) -> Vec<B> {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    vec![
        label(id::NAME_LABEL, tr(t::NAME_LABEL)).transparent().focus(id::NAME).at(8, 8, 264, 13),
        edit(id::NAME).at(8, 27, 180, 21).tab(0),
        ctl(
            id::ALLOW,
            Kind::Button(Button { caption: tr(t::ALLOW), default: true, ..Default::default() }),
        )
        .at(192, 26, 80, 23)
        .tab(1),
        // the code's modules stretched to the square, one pixel each in the picture; white
        // until the core has made the key
        ctl(
            id::IMAGE,
            Kind::Image(Image { stretch: true, picture: Some(blank()), ..Default::default() }),
        )
        .at(8, 56, 264, 264),
        label(id::NOTE, tr(t::NAME_NOTE)).transparent().wrap().at(8, 326, 264, 80),
        ctl(id::LINE, Kind::Edit(Edit { read_only: true, word_wrap: false, ..Default::default() }))
            .at(8, 414, 180, 21)
            .tab(2),
        button(id::COPY, tr(t::COPY)).at(192, 413, 80, 23).tab(3),
        cancel(id::CLOSE, tr(t::CLOSE)).at(192, 445, 80, 23).tab(4),
    ]
}
