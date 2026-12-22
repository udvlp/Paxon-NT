//! File › Files on …: the folders of the core on another computer, to fetch received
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
    /// To choose a folder: the default one.
    pub const DEFAULT: &str = "default";
    pub const NOTE: &str = "note";
    pub const TAKE: &str = "take";
    /// In place of [`TAKE`] to choose a folder.
    pub const CHOOSE: &str = "choose";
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
        390,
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
        .at(8, 29, 544, 260)
        .tab(0),
        button(id::UP, tr(t::UP)).at(8, 295, 150, 23).tab(1),
        button(id::DEFAULT, tr(t::DEFAULT)).at(162, 295, 150, 23).hidden().tab(2),
        label(id::NOTE, String::new()).transparent().wrap().at(8, 323, 544, 32),
        button(id::TAKE, tr(t::DOWNLOAD)).at(352, 359, 116, 23).tab(3),
        button(id::CHOOSE, tr(t::CHOOSE)).at(308, 359, 160, 23).hidden().tab(4),
        cancel(id::CANCEL, tr(t::CLOSE)).at(473, 359, 79, 23).tab(5),
    ])
    .finish(fonts)
}
