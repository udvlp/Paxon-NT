//! The properties of PaxNet, the node: its callsign, the channels it works on, its texts,
//! beacons and the stations that may not connect.

use super::dsl::{B, cancel, ctl, edit, label, ok, tab_page, tabs, window};
use i18n::Language;
use i18n::form::node_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "node_device";
    pub const PAGES: &str = "pages";
    pub const NODE_PAGE: &str = "node_page";
    pub const STATUS: &str = "status";
    pub const CALL_LABEL: &str = "call_label";
    pub const CALL: &str = "call";
    pub const SSID_LOW_LABEL: &str = "ssid_low_label";
    pub const SSID_LOW: &str = "ssid_low";
    pub const SSID_HIGH_LABEL: &str = "ssid_high_label";
    pub const SSID_HIGH: &str = "ssid_high";
    pub const TIMEOUT_LABEL: &str = "timeout_label";
    pub const TIMEOUT: &str = "timeout";
    pub const CONNECTS_LABEL: &str = "connects_label";
    pub const CONNECTS: &str = "connects";
    pub const PORTS_LABEL: &str = "ports_label";
    pub const PORTS: &str = "ports";
    pub const TEXTS_PAGE: &str = "texts_page";
    pub const GREETING_LABEL: &str = "greeting_label";
    pub const GREETING: &str = "greeting";
    pub const INFO_LABEL: &str = "info_label";
    pub const INFO: &str = "info";
    pub const NEWS_LABEL: &str = "news_label";
    pub const NEWS: &str = "news";
    pub const HELP_LABEL: &str = "help_label";
    pub const HELP: &str = "help";
    pub const BEACONS_PAGE: &str = "beacons_page";
    pub const BEACONS_LABEL: &str = "beacons_label";
    pub const BEACONS: &str = "beacons";
    pub const BEACONS_HINT: &str = "beacons_hint";
    pub const BLOCKED_PAGE: &str = "blocked_page";
    pub const BLOCKED_LABEL: &str = "blocked_label";
    pub const BLOCKED: &str = "blocked";
    pub const BLOCKED_HINT: &str = "blocked_hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// Width of the controls on a page.
const WIDTH: i32 = 415;

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let head = |id: &str, text: i18n::Id, to: &str| label(id, tr(text)).transparent().focus(to);
    let memo = |id: &str| -> B {
        ctl(
            id,
            Kind::Edit(Edit {
                multiline: true,
                scroll_bars: ScrollBars::Both,
                word_wrap: false,
                auto_select: false,
                ..Default::default()
            }),
        )
    };
    // a text of the node below its label
    let text = |n: i32, label_id: &str, text: i18n::Id, id: &str| -> [B; 2] {
        let y = 12 + 90 * n;
        [head(label_id, text, id).at(12, y, WIDTH, 13), memo(id).at(12, y + 19, WIDTH, 61).tab(n)]
    };
    let texts = [
        text(0, id::GREETING_LABEL, t::GREETING_LABEL, id::GREETING),
        text(1, id::INFO_LABEL, t::INFO_LABEL, id::INFO),
        text(2, id::NEWS_LABEL, t::NEWS_LABEL, id::NEWS),
        text(3, id::HELP_LABEL, t::HELP_LABEL, id::HELP),
    ];
    window(
        id::FORM,
        463,
        443,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons {
                minimize: false,
                maximize: false,
                help: true,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        tabs(id::PAGES, id::NODE_PAGE).at(6, 6, 451, 403).tab(0).children([
            tab_page(id::NODE_PAGE, tr(t::NODE_PAGE)).children([
                label(id::STATUS, tr(t::STATUS)).transparent().wrap().at(12, 12, WIDTH, 26),
                head(id::CALL_LABEL, t::CALL_LABEL, id::CALL).at(12, 46, 190, 13),
                edit(id::CALL).at(12, 65, 120, 21).tab(0),
                head(id::SSID_LOW_LABEL, t::SSID_LOW_LABEL, id::SSID_LOW).at(212, 46, 90, 13),
                edit(id::SSID_LOW).numbers().at(212, 65, 60, 21).tab(1),
                head(id::SSID_HIGH_LABEL, t::SSID_HIGH_LABEL, id::SSID_HIGH).at(317, 46, 90, 13),
                edit(id::SSID_HIGH).numbers().at(317, 65, 60, 21).tab(2),
                head(id::TIMEOUT_LABEL, t::TIMEOUT_LABEL, id::TIMEOUT).at(12, 95, 190, 13),
                edit(id::TIMEOUT).numbers().at(12, 114, 60, 21).tab(3),
                head(id::CONNECTS_LABEL, t::CONNECTS_LABEL, id::CONNECTS).at(212, 95, 215, 13),
                edit(id::CONNECTS).numbers().at(212, 114, 60, 21).tab(4),
                head(id::PORTS_LABEL, t::PORTS_LABEL, id::PORTS).at(12, 144, WIDTH, 13),
                ctl(
                    id::PORTS,
                    Kind::ListView(ListView {
                        columns: vec![
                            Column {
                                caption: tr(t::PORTS_COLUMN_1),
                                width: 60,
                                ..Default::default()
                            },
                            Column {
                                caption: tr(t::PORTS_COLUMN_2),
                                width: 330,
                                ..Default::default()
                            },
                        ],
                        read_only: true,
                        checkboxes: true,
                        ..Default::default()
                    }),
                )
                .at(12, 163, WIDTH, 200)
                .tab(5),
            ]),
            tab_page(id::TEXTS_PAGE, tr(t::TEXTS_PAGE)).children(texts.into_iter().flatten()),
            tab_page(id::BEACONS_PAGE, tr(t::BEACONS_PAGE)).children([
                head(id::BEACONS_LABEL, t::BEACONS_LABEL, id::BEACONS).at(12, 12, WIDTH, 13),
                memo(id::BEACONS).at(12, 31, WIDTH, 262).tab(0),
                label(id::BEACONS_HINT, tr(t::BEACONS_HINT))
                    .transparent()
                    .wrap()
                    .at(12, 303, WIDTH, 60),
            ]),
            tab_page(id::BLOCKED_PAGE, tr(t::BLOCKED_PAGE)).children([
                head(id::BLOCKED_LABEL, t::BLOCKED_LABEL, id::BLOCKED).at(12, 12, WIDTH, 13),
                memo(id::BLOCKED).at(12, 31, WIDTH, 262).tab(0),
                label(id::BLOCKED_HINT, tr(t::BLOCKED_HINT))
                    .transparent()
                    .wrap()
                    .no_accel()
                    .at(12, 303, WIDTH, 60),
            ]),
        ]),
        ok(id::OK, tr(t::OK)).at(294, 414, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(378, 414, 79, 23).tab(2).no_tab_stop(),
    ])
    .finish(fonts)
}
