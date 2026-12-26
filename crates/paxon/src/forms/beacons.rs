//! Connection › Beacon while there are beacons that repeat: their list, each switched on or off
//! with its box (not in Paxon 3).

use super::dsl::{button, cancel, ctl, label, window};
use i18n::Language;
use i18n::form::beacons as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "beacons";
    pub const LIST_LABEL: &str = "list_label";
    pub const LIST: &str = "list";
    pub const NEW: &str = "new";
    pub const EDIT: &str = "edit";
    pub const DELETE: &str = "delete";
    pub const CLOSE: &str = "close";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let column =
        |caption: i18n::Id, width| Column { caption: tr(caption), width, ..Default::default() };
    window(
        id::FORM,
        690,
        292,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        label(id::LIST_LABEL, tr(t::LIST_LABEL)).transparent().focus(id::LIST).at(8, 10, 674, 13),
        ctl(
            id::LIST,
            Kind::ListView(ListView {
                columns: vec![
                    column(t::COLUMN_1, 84),
                    column(t::COLUMN_2, 100),
                    column(t::COLUMN_3, 128),
                    column(t::COLUMN_4, 62),
                    column(t::COLUMN_5, 62),
                    column(t::COLUMN_6, 112),
                    column(t::COLUMN_7, 102),
                ],
                checkboxes: true,
                row_select: true,
                read_only: true,
                ..Default::default()
            }),
        )
        .at(8, 29, 674, 222)
        .tab(0),
        button(id::NEW, tr(t::NEW)).at(8, 261, 87, 23).tab(1),
        button(id::EDIT, tr(t::EDIT)).at(100, 261, 87, 23).disabled().tab(2),
        button(id::DELETE, tr(t::DELETE)).at(192, 261, 87, 23).disabled().tab(3),
        cancel(id::CLOSE, tr(t::CLOSE)).at(595, 261, 87, 23).tab(4),
    ])
    .finish(fonts)
}
