//! Parts that several forms have: the AX.25 page of the device dialogs and the panel with
//! the link to the station database on the settings pages.

use super::ax25_page as id;
use super::dsl::{B, anchor, check, ctl, edit, label, panel, tab_page};
use i18n::Language;
use widgets::Rgb;
use widgets::widget::{Cursor, Edge, Kind, Label};

/// The texts of the AX.25 page in the catalog of the form it is on.
pub struct Ax25Texts {
    pub page: i18n::Id,
    pub max_frame: i18n::Id,
    pub rtt: i18n::Id,
    pub tries: i18n::Id,
    pub t2: i18n::Id,
    pub t3: i18n::Id,
    pub i_poll: i18n::Id,
    pub max_links: i18n::Id,
    pub digipeat: i18n::Id,
    pub ui_poll: i18n::Id,
}

/// The AX.25 page of the AXUDP and the TNC device dialogs: a label and an edit for each
/// parameter, then the two switches.
pub fn ax25_page(lang: Language, t: &Ax25Texts) -> B {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let rows = [
        (id::MAX_FRAME_LABEL, t.max_frame, id::MAX_FRAME),
        (id::RTT_LABEL, t.rtt, id::RTT),
        (id::TRIES_LABEL, t.tries, id::TRIES),
        (id::T2_LABEL, t.t2, id::T2),
        (id::T3_LABEL, t.t3, id::T3),
        (id::I_POLL_LABEL, t.i_poll, id::I_POLL),
        (id::MAX_LINKS_LABEL, t.max_links, id::MAX_LINKS),
    ];
    // one row every 28 pixels; the labels first, then the edits (the order of the DFM)
    let y = |row: usize| 28 * row as i32;
    let labels = rows.iter().enumerate().map(|(row, &(name, text, field))| {
        label(name, tr(text)).transparent().focus(field).at(12, 16 + y(row), 260, 13)
    });
    let edits = rows.iter().enumerate().map(|(row, &(_, _, name))| {
        edit(name).numbers().at(280, 12 + y(row), 60, 21).tab(row as i32)
    });
    tab_page(id::AX25_PAGE, tr(t.page)).image(1).children(labels).children(edits).children([
        check(id::DIGIPEAT, tr(t.digipeat)).at(12, 210, 260, 17).tab(7),
        check(id::UI_POLL, tr(t.ui_poll)).at(12, 234, 260, 17).tab(8),
    ])
}

/// The yellow panel `panel_id` at the bottom of the texts, remote and sounds pages with the
/// link `link_id` (its text `text`, `link_width` wide) to the station database.
pub fn database_panel(
    panel_id: &str,
    link_id: &str,
    text: String,
    link_width: i32,
    cursor: Option<Cursor>,
) -> B {
    let mut link = ctl(
        link_id,
        Kind::Label(Label {
            caption: text,
            transparent: true,
            own_color: true,
            clickable: true,
            ..Default::default()
        }),
    )
    .at(12, 6, link_width, 13)
    .font_color(Rgb::new(0, 0, 128));
    if let Some(cursor) = cursor {
        link = link.cursor(cursor);
    }
    panel(panel_id, Edge::Sunken)
        .inner(Edge::Raised)
        .at(6, 244, 431, 25)
        .anchors(anchor::LEFT_RIGHT_BOTTOM)
        .color(Rgb::new(255, 255, 225))
        .children([link])
}
