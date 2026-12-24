//! A picture made smaller before it is sent, from the send dialog (not in Paxon 3).

use super::dsl::{cancel, combo, ctl, label, window};
use i18n::Language;
use i18n::form::send_file_picture as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "send_file_picture";
    pub const ORIGINAL: &str = "original";
    pub const PREVIEW: &str = "preview";
    pub const EDGE_LABEL: &str = "edge_label";
    pub const EDGE: &str = "edge";
    pub const QUALITY_LABEL: &str = "quality_label";
    pub const QUALITY: &str = "quality";
    pub const QUALITY_UPDOWN: &str = "quality_updown";
    pub const RESULT: &str = "result";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The room of the preview.
pub const PREVIEW: (u32, u32) = (314, 236);

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        330,
        380,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        label(id::ORIGINAL, String::new()).transparent().no_accel().at(8, 8, 314, 13),
        ctl(id::PREVIEW, Kind::Image(Image { center: true, ..Default::default() })).at(
            8,
            27,
            PREVIEW.0 as i32,
            PREVIEW.1 as i32,
        ),
        label(id::EDGE_LABEL, tr(t::EDGE_LABEL)).transparent().focus(id::EDGE).at(8, 271, 200, 13),
        combo(id::EDGE, ComboStyle::DropDownList).at(8, 290, 110, 21).tab(0),
        label(id::QUALITY_LABEL, tr(t::QUALITY_LABEL))
            .transparent()
            .focus(id::QUALITY)
            .at(212, 271, 110, 13),
        ctl(
            id::QUALITY,
            Kind::Edit(Edit {
                text: "60".into(),
                word_wrap: false,
                max_length: 2,
                numbers_only: true,
                align: HAlign::Right,
                exit_events: true,
                ..Default::default()
            }),
        )
        .at(212, 290, 41, 21)
        .tab(1),
        ctl(
            id::QUALITY_UPDOWN,
            Kind::UpDown(UpDown {
                buddy: Some(id::QUALITY.into()),
                min: crate::picture::MIN_QUALITY.into(),
                max: crate::picture::MAX_QUALITY.into(),
                position: 60,
                increment: 5,
                thousands: false,
            }),
        )
        .at(253, 290, 13, 21)
        .tab(2),
        label(id::RESULT, String::new()).transparent().no_accel().at(8, 321, 314, 13),
        ctl(
            id::OK,
            Kind::Button(Button { caption: tr(t::OK), default: true, ..Default::default() }),
        )
        .at(155, 349, 81, 23)
        .disabled()
        .tab(3),
        cancel(id::CANCEL, tr(t::CANCEL)).at(241, 349, 81, 23).tab(4),
    ])
    .finish(fonts)
}
