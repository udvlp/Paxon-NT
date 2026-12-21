//! The core switcher, Manage...: the cores on other computers it offers (its favourites), their
//! short names, order and access (Change access: the dialog of Add another computer); removed
//! here, added with Add another computer (not in Paxon 3).

use super::dsl::{button, cancel, ctl, edit, label, ok, window};
use i18n::Language;
use i18n::form::core_favorites as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "core_favorites";
    pub const LIST_LABEL: &str = "list_label";
    pub const FAVORITES: &str = "favorites";
    pub const UP: &str = "up";
    pub const DOWN: &str = "down";
    pub const REMOVE: &str = "remove";
    pub const CHANGE_ACCESS: &str = "change_access";
    pub const NAME_LABEL: &str = "name_label";
    pub const NAME: &str = "name";
    pub const NOTE: &str = "note";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let column =
        |caption: i18n::Id, width| Column { caption: tr(caption), width, ..Default::default() };
    window(
        id::FORM,
        420,
        344,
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
        label(id::LIST_LABEL, tr(t::LIST_LABEL))
            .transparent()
            .focus(id::FAVORITES)
            .at(8, 10, 310, 13),
        ctl(
            id::FAVORITES,
            Kind::ListView(ListView {
                columns: vec![column(t::COLUMN_1, 110), column(t::COLUMN_2, 156)],
                row_select: true,
                read_only: true,
                ..Default::default()
            }),
        )
        .at(8, 29, 290, 190)
        .tab(0),
        button(id::UP, tr(t::UP)).at(306, 29, 106, 23).tab(1),
        button(id::DOWN, tr(t::DOWN)).at(306, 56, 106, 23).tab(2),
        button(id::REMOVE, tr(t::REMOVE)).at(306, 83, 106, 23).tab(3),
        button(id::CHANGE_ACCESS, tr(t::CHANGE_ACCESS)).at(306, 118, 106, 23).tab(4),
        label(id::NAME_LABEL, tr(t::NAME_LABEL)).transparent().focus(id::NAME).at(8, 226, 290, 13),
        edit(id::NAME).at(8, 245, 290, 21).tab(5),
        label(id::NOTE, tr(t::NOTE)).transparent().wrap().at(8, 274, 404, 32),
        ok(id::OK, tr(t::OK)).at(249, 313, 79, 23).tab(6),
        cancel(id::CANCEL, tr(t::CANCEL)).at(333, 313, 79, 23).tab(7),
    ])
    .finish(fonts)
}
