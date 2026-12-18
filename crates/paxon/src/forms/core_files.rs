//! File › Files on the core: the folders of the core on another computer, to fetch received
//! files from it or to choose a folder of the settings there.

use super::dsl::{button, cancel, ctl, label, window};
use i18n::Language;
use i18n::form::core_files as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "core_files";
    pub const PATH: &str = "path";
    pub const LIST: &str = "list";
    pub const UP: &str = "up";
    pub const PLACES: &str = "places";
    pub const NOTE: &str = "note";
    pub const TAKE: &str = "take";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let column = |caption: i18n::Id, width, align| Column {
        caption: tr(caption),
        width,
        align,
        ..Default::default()
    };
    window(
        id::FORM,
        560,
        380,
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
    .children([
        label(id::PATH, String::new()).transparent().at(8, 10, 544, 13),
        ctl(
            id::LIST,
            Kind::ListView(ListView {
                columns: vec![
                    column(t::COLUMN_NAME, 300, HAlign::Left),
                    column(t::COLUMN_SIZE, 90, HAlign::Right),
                    column(t::COLUMN_CHANGED, 130, HAlign::Left),
                ],
                row_select: true,
                read_only: true,
                ..Default::default()
            }),
        )
        .at(8, 28, 544, 260)
        .tab(0),
        button(id::UP, tr(t::UP)).at(8, 294, 150, 23).tab(1),
        button(id::PLACES, tr(t::PLACES)).at(162, 294, 150, 23).tab(2),
        label(id::NOTE, String::new()).transparent().wrap().at(8, 322, 544, 26),
        button(id::TAKE, tr(t::DOWNLOAD)).at(352, 349, 116, 23).tab(3),
        cancel(id::CANCEL, tr(t::CLOSE)).at(473, 349, 79, 23).tab(4),
    ])
    .finish(fonts)
}
