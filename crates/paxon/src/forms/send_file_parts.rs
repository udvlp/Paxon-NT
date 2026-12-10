//! The dialog that picks the parts of a split file.

use super::dsl::{anchor, cancel, ctl, label, ok, window};
use i18n::Language;
use i18n::form::send_file_parts as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "send_file_parts";
    pub const FILE_NAME: &str = "file_name";
    pub const CANCEL: &str = "cancel";
    pub const OK: &str = "ok";
    pub const PARTS: &str = "parts";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        175,
        219,
        Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            min_width: 183,
            min_height: 140,
            ..Default::default()
        },
    )
    .children([
        label(id::FILE_NAME, tr(t::FILE_NAME)).at(6, 6, 163, 13),
        cancel(id::CANCEL, tr(t::CANCEL)).at(90, 190, 79, 23).anchors(anchor::RIGHT_BOTTOM).tab(2),
        ok(id::OK, tr(t::OK)).at(6, 190, 79, 23).anchors(anchor::RIGHT_BOTTOM).tab(1),
        ctl(
            id::PARTS,
            Kind::ListView(ListView {
                columns: vec![Column {
                    width: 147,
                    min_width: 147,
                    max_width: 147,
                    ..Default::default()
                }],
                checkboxes: true,
                multi_select: true,
                show_headers: false,
                read_only: true,
                hide_selection: false,
                ..Default::default()
            }),
        )
        .at(6, 24, 163, 161)
        .anchors(Anchors::ALL)
        .tab(0)
        .mouse_events(),
    ])
    .finish(fonts)
}
