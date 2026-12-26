//! Parts that several forms have: the AX.25 page of the device dialogs and the panel with
//! the link to the station database on the settings pages.

use super::ax25_page as id;
use super::device_name as name;
use super::dsl::{B, anchor, check, combo, ctl, edit, label, panel, tab_page};
use i18n::Language;
use widgets::Rgb;
use widgets::widget::{ComboStyle, Cursor, Edge, Kind, Label, VAlign};

/// The texts of the AX.25 page in the catalog of the form it is on.
pub struct Ax25Texts {
    pub page: i18n::Id,
    pub max_frame: i18n::Id,
    pub rtt: i18n::Id,
    pub tries: i18n::Id,
    pub min_outage: i18n::Id,
    pub t2: i18n::Id,
    pub t3: i18n::Id,
    pub i_poll: i18n::Id,
    pub max_links: i18n::Id,
    pub version: i18n::Id,
    pub max_frame_ext: i18n::Id,
    pub digipeat: i18n::Id,
    pub ui_poll: i18n::Id,
}

/// How much taller the device dialogs are than in Paxon 3.11: the AX.25 page has the rows of
/// the shortest outage and of AX.25 2.2 (version, maxframe with modulo 128).
pub const AX25_EXTRA_HEIGHT: i32 = 84;

/// The items of the version list, in the order of [`ax25::Version`] (2.0, 2.2 accepted, 2.2
/// accepted and offered).
pub fn ax25_versions(lang: Language) -> Vec<String> {
    use i18n::device as d;
    [d::AX25_V20, d::AX25_V22_ACCEPT, d::AX25_V22_CONNECT]
        .iter()
        .map(|id| id.text_in(lang).to_string())
        .collect()
}

/// The AX.25 page of the AXUDP and the TNC device dialogs: a label and an edit for each
/// parameter, the version of AX.25 and the maxframe of modulo 128 (these three not in Paxon
/// 3.11), then
/// the two switches.
pub fn ax25_page(lang: Language, t: &Ax25Texts) -> B {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let rows = [
        (id::MAX_FRAME_LABEL, t.max_frame, id::MAX_FRAME),
        (id::RTT_LABEL, t.rtt, id::RTT),
        (id::TRIES_LABEL, t.tries, id::TRIES),
        // not in Paxon 3.11: @L, which acts together with the tries
        (id::MIN_OUTAGE_LABEL, t.min_outage, id::MIN_OUTAGE),
        (id::T2_LABEL, t.t2, id::T2),
        (id::T3_LABEL, t.t3, id::T3),
        (id::I_POLL_LABEL, t.i_poll, id::I_POLL),
        (id::MAX_LINKS_LABEL, t.max_links, id::MAX_LINKS),
    ];
    // one row every 28 pixels; the labels first, then the edits (the order of the DFM)
    let y = |row: usize| 28 * row as i32;
    let labels = rows.iter().enumerate().map(|(row, &(name, text, field))| {
        label(name, tr(text)).transparent().focus(field).at(12, 15 + y(row), 260, 13)
    });
    let edits = rows.iter().enumerate().map(|(row, &(_, _, name))| {
        edit(name).numbers().at(280, 12 + y(row), 60, 21).tab(row as i32)
    });
    let next = rows.len();
    let versions = ax25_versions(lang);
    tab_page(id::AX25_PAGE, tr(t.page)).image(1).children(labels).children(edits).children([
        label(id::VERSION_LABEL, tr(t.version)).transparent().focus(id::VERSION).at(
            12,
            15 + y(next),
            150,
            13,
        ),
        combo(id::VERSION, ComboStyle::DropDownList)
            .at(170, 12 + y(next), 170, 21)
            .with(move |c| c.set_items(&versions, None))
            .tab(next as i32),
        label(id::MAX_FRAME_EXT_LABEL, tr(t.max_frame_ext))
            .transparent()
            .focus(id::MAX_FRAME_EXT)
            .at(12, 15 + y(next + 1), 260, 13),
        edit(id::MAX_FRAME_EXT).numbers().at(280, 12 + y(next + 1), 60, 21).tab(next as i32 + 1),
        check(id::DIGIPEAT, tr(t.digipeat))
            .at(12, 210 + AX25_EXTRA_HEIGHT, 260, 17)
            .tab(next as i32 + 2),
        check(id::UI_POLL, tr(t.ui_poll))
            .at(12, 234 + AX25_EXTRA_HEIGHT, 260, 17)
            .tab(next as i32 + 3),
    ])
}

/// The label and the field for the name of a device, `width` wide, the label at `x`, `y`.
pub fn device_name(caption: String, (x, y): (i32, i32), width: i32, tab: i32) -> [B; 2] {
    [
        label(name::NAME_LABEL, caption).transparent().focus(name::NAME).at(x, y, width, 13),
        edit(name::NAME).at(x, y + 19, width, 21).tab(tab),
    ]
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
            // in the middle of the panel whatever the font's height (Segoe UI is higher)
            valign: VAlign::Center,
            ..Default::default()
        }),
    )
    .at(8, 2, link_width, 21)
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
