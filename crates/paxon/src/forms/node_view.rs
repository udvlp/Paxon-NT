//! The window of PaxNet, the node (not in Paxon 3): its neighbours, the destinations it knows
//! and the stations connected to it or through it.

use super::dsl::{B, button, ctl, edit, label, tab_page, tabs, window};
use i18n::Language;
use i18n::form::node_view as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "node_view";
    pub const STATUS: &str = "status";
    pub const PAGES: &str = "pages";
    pub const NEIGHBOURS_PAGE: &str = "neighbours_page";
    pub const NEIGHBOURS: &str = "neighbours";
    pub const RECONNECT: &str = "reconnect";
    pub const DESTINATIONS_PAGE: &str = "destinations_page";
    pub const SEARCH_LABEL: &str = "search_label";
    pub const SEARCH: &str = "search";
    pub const COUNT: &str = "count";
    pub const DESTINATIONS: &str = "destinations";
    pub const VISITORS_PAGE: &str = "visitors_page";
    pub const VISITORS: &str = "visitors";
    pub const DISCONNECT: &str = "disconnect";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let top = Anchors { left: true, top: true, right: true, bottom: false };
    let bottom_right = Anchors { left: false, top: false, right: true, bottom: true };
    let top_right = Anchors { left: false, top: true, right: true, bottom: false };
    let list = |id: &str, columns: &[(i18n::Id, i32)]| -> B {
        let column = |&(caption, width): &(i18n::Id, i32)| Column {
            caption: tr(caption),
            width,
            ..Default::default()
        };
        ctl(
            id,
            Kind::ListView(ListView {
                columns: columns.iter().map(column).collect(),
                row_select: true,
                read_only: true,
                hide_selection: false,
                ..Default::default()
            }),
        )
        .anchors(Anchors::ALL)
    };
    let neighbours = [
        (t::NEIGHBOURS_COLUMN_1, 90),
        (t::NEIGHBOURS_COLUMN_2, 114),
        (t::NEIGHBOURS_COLUMN_3, 72),
        (t::NEIGHBOURS_COLUMN_4, 104),
        (t::NEIGHBOURS_COLUMN_5, 110),
        (t::NEIGHBOURS_COLUMN_6, 60),
        (t::NEIGHBOURS_COLUMN_7, 92),
    ];
    let destinations = [
        (t::DESTINATIONS_COLUMN_1, 130),
        (t::DESTINATIONS_COLUMN_2, 90),
        (t::DESTINATIONS_COLUMN_3, 90),
        (t::DESTINATIONS_COLUMN_4, 90),
        (t::DESTINATIONS_COLUMN_5, 130),
    ];
    let visitors = [
        (t::VISITORS_COLUMN_1, 90),
        (t::VISITORS_COLUMN_2, 150),
        (t::VISITORS_COLUMN_3, 130),
        (t::VISITORS_COLUMN_4, 120),
        (t::VISITORS_COLUMN_5, 120),
    ];
    window(
        id::FORM,
        704,
        380,
        Window {
            caption: tr(t::TITLE),
            border: Border::ResizableToolWindow,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            outer_size: Some((720, 419)),
            key_preview: true,
            active_control: Some(id::NEIGHBOURS.into()),
            ..Default::default()
        },
    )
    .children([
        label(id::STATUS, String::new()).no_accel().at(8, 8, 688, 16).anchors(top),
        tabs(id::PAGES, id::NEIGHBOURS_PAGE)
            .at(6, 30, 692, 344)
            .anchors(Anchors::ALL)
            .tab(0)
            .children([
                tab_page(id::NEIGHBOURS_PAGE, tr(t::NEIGHBOURS_PAGE)).children([
                    list(id::NEIGHBOURS, &neighbours).at(8, 8, 668, 267).tab(0),
                    button(id::RECONNECT, tr(t::RECONNECT))
                        .at(536, 283, 140, 23)
                        .anchors(bottom_right)
                        .tab(1)
                        .disabled(),
                ]),
                tab_page(id::DESTINATIONS_PAGE, tr(t::DESTINATIONS_PAGE)).children([
                    label(id::SEARCH_LABEL, tr(t::SEARCH_LABEL))
                        .transparent()
                        .focus(id::SEARCH)
                        .at(8, 8, 300, 13),
                    edit(id::SEARCH).at(8, 27, 180, 21).tab(0),
                    label(id::COUNT, String::new())
                        .transparent()
                        .text_align(HAlign::Right, VAlign::Top)
                        .at(476, 31, 200, 13)
                        .anchors(top_right),
                    list(id::DESTINATIONS, &destinations).at(8, 56, 668, 250).tab(1),
                ]),
                tab_page(id::VISITORS_PAGE, tr(t::VISITORS_PAGE)).children([
                    list(id::VISITORS, &visitors).at(8, 8, 668, 267).tab(0),
                    button(id::DISCONNECT, tr(t::DISCONNECT))
                        .at(536, 283, 140, 23)
                        .anchors(bottom_right)
                        .tab(1)
                        .disabled(),
                ]),
            ]),
    ])
    .finish(fonts)
}
