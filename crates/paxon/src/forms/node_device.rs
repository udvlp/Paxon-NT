//! The settings of PaxNet, the node (Tools › PaxNet): whether it runs, its callsign, the channels it works on and what it does
//! on each, its neighbours, NET/ROM and FlexNet, its mailbox, its texts and the stations that may
//! not connect.

use super::dsl::{B, anchor, cancel, check, ctl, edit, group, label, tab_page, tabs, window};
use i18n::Language;
use i18n::form::node_device as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "node_device";
    pub const PAGES: &str = "pages";
    pub const NODE_PAGE: &str = "node_page";
    pub const RUNNING: &str = "running";
    pub const RUNNING_HINT: &str = "running_hint";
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
    pub const SYSOP_PASSWORD_LABEL: &str = "sysop_password_label";
    pub const SYSOP_PASSWORD: &str = "sysop_password";
    pub const SYSOP_PASSWORD_HINT: &str = "sysop_password_hint";
    pub const CHANNELS_PAGE: &str = "channels_page";
    pub const PORTS_LABEL: &str = "ports_label";
    pub const PORTS: &str = "ports";
    pub const CHANNEL_GROUP: &str = "channel_group";
    pub const NUMBER_LABEL: &str = "number_label";
    pub const NUMBER: &str = "number";
    pub const USERS: &str = "users";
    pub const ONLY: &str = "only";
    pub const FIND: &str = "find";
    pub const NETROM: &str = "netrom";
    pub const DAMA: &str = "dama";
    pub const SHARED_LABEL: &str = "shared_label";
    pub const SHARED: &str = "shared";
    pub const LINKS_PAGE: &str = "links_page";
    pub const LINKS_LABEL: &str = "links_label";
    pub const LINKS: &str = "links";
    pub const LINKS_HINT: &str = "links_hint";
    pub const LINKS_MARKS: &str = "links_marks";
    pub const LINKS_MARKS_SIGNS: &str = "links_marks_signs";
    pub const LINKS_MARKS_TEXTS: &str = "links_marks_texts";
    pub const NET_PAGE: &str = "net_page";
    pub const NETROM_GROUP: &str = "netrom_group";
    pub const ALIAS_LABEL: &str = "alias_label";
    pub const ALIAS: &str = "alias";
    pub const NODES_MINUTES_LABEL: &str = "nodes_minutes_label";
    pub const NODES_MINUTES: &str = "nodes_minutes";
    pub const FLEXNET_GROUP: &str = "flexnet_group";
    pub const HORIZON_LABEL: &str = "horizon_label";
    pub const HORIZON: &str = "horizon";
    pub const SEARCH_LABEL: &str = "search_label";
    pub const SEARCH: &str = "search";
    pub const SEARCH_HINT: &str = "search_hint";
    pub const CONVERS_PAGE: &str = "convers_page";
    pub const CONVERS_HINT: &str = "convers_hint";
    pub const CONVERS_LINKS_LABEL: &str = "convers_links_label";
    pub const CONVERS_LINKS: &str = "convers_links";
    pub const CONVERS_LINKS_HINT: &str = "convers_links_hint";
    pub const MAILBOX_PAGE: &str = "mailbox_page";
    pub const MAILBOX_ON: &str = "mailbox_on";
    pub const MAILBOX_HINT: &str = "mailbox_hint";
    pub const MAILBOX_SSID_LABEL: &str = "mailbox_ssid_label";
    pub const MAILBOX_SSID: &str = "mailbox_ssid";
    pub const READ_DAYS_LABEL: &str = "read_days_label";
    pub const READ_DAYS: &str = "read_days";
    pub const UNREAD_DAYS_LABEL: &str = "unread_days_label";
    pub const UNREAD_DAYS: &str = "unread_days";
    pub const MAX_SIZE_LABEL: &str = "max_size_label";
    pub const MAX_SIZE: &str = "max_size";
    pub const MAX_DAY_LABEL: &str = "max_day_label";
    pub const MAX_DAY: &str = "max_day";
    pub const MAX_TOTAL_LABEL: &str = "max_total_label";
    pub const MAX_TOTAL: &str = "max_total";
    pub const BOARDS_LABEL: &str = "boards_label";
    pub const BOARDS: &str = "boards";
    pub const BOARDS_HINT: &str = "boards_hint";
    pub const MAILBOX_GREETING_LABEL: &str = "mailbox_greeting_label";
    pub const MAILBOX_GREETING: &str = "mailbox_greeting";
    pub const MAILBOX_INFO_LABEL: &str = "mailbox_info_label";
    pub const MAILBOX_INFO: &str = "mailbox_info";
    /// What there is to set of the mailbox.
    pub const OF_MAILBOX: [&str; 10] = [
        MAILBOX_ON,
        MAILBOX_SSID,
        READ_DAYS,
        UNREAD_DAYS,
        MAX_SIZE,
        MAX_DAY,
        MAX_TOTAL,
        BOARDS,
        MAILBOX_GREETING,
        MAILBOX_INFO,
    ];
    pub const TEXTS_PAGE: &str = "texts_page";
    pub const GREETING_LABEL: &str = "greeting_label";
    pub const GREETING: &str = "greeting";
    pub const INFO_LABEL: &str = "info_label";
    pub const INFO: &str = "info";
    pub const NEWS_LABEL: &str = "news_label";
    pub const NEWS: &str = "news";
    pub const HELP_LABEL: &str = "help_label";
    pub const HELP: &str = "help";
    pub const COMMANDS_PAGE: &str = "commands_page";
    pub const COMMANDS_LABEL: &str = "commands_label";
    pub const COMMANDS: &str = "commands";
    pub const COMMANDS_HINT: &str = "commands_hint";
    pub const BLOCKED_PAGE: &str = "blocked_page";
    pub const BLOCKED_LABEL: &str = "blocked_label";
    pub const BLOCKED: &str = "blocked";
    pub const BLOCKED_HINT: &str = "blocked_hint";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The characters at the end of a neighbour, one per line as their meanings beside them.
const MARKS: &str = "-\n!\n>\n)\n+\n=\n<";
/// Width of the controls on a page.
const PAGE: i32 = 503;
/// The outer size of the window, and its smallest one.
pub const WIDTH: i32 = 567;
const HEIGHT: i32 = 482;

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    // the lists and texts grow with the window, what is below them stays at the bottom
    let (top, bottom) = (anchor::LEFT_TOP_RIGHT, anchor::LEFT_RIGHT_BOTTOM);
    let head = |id: &str, text: i18n::Id, to: &str| label(id, tr(text)).transparent().focus(to);
    let hint = |id: &str, text: i18n::Id| label(id, tr(text)).transparent().wrap().no_accel();
    let bars = |id: &str, scroll_bars: ScrollBars| -> B {
        ctl(
            id,
            Kind::Edit(Edit {
                multiline: true,
                scroll_bars,
                word_wrap: false,
                auto_select: false,
                ..Default::default()
            }),
        )
    };
    let memo = |id: &str| bars(id, ScrollBars::Both);
    // (a text wraps, a list has an entry per line)
    let prose = |id: &str| bars(id, ScrollBars::Vertical).wrap();
    let column = |caption: i18n::Id, width: i32| Column {
        caption: tr(caption),
        width,
        ..Default::default()
    };
    // a text of the node below its label
    let text = |n: i32, label_id: &str, text: i18n::Id, id: &str| -> [B; 2] {
        let y = 12 + 90 * n;
        [
            head(label_id, text, id).at(12, y, PAGE, 13).anchors(top).share(n, 4),
            prose(id).at(12, y + 19, PAGE, 61).anchors(Anchors::ALL).share(n, 4).tab(n),
        ]
    };
    let texts = [
        text(0, id::GREETING_LABEL, t::GREETING_LABEL, id::GREETING),
        text(1, id::INFO_LABEL, t::INFO_LABEL, id::INFO),
        text(2, id::NEWS_LABEL, t::NEWS_LABEL, id::NEWS),
        text(3, id::HELP_LABEL, t::HELP_LABEL, id::HELP),
    ];
    // a number of the mailbox behind its label: three rows in two columns
    let value = |n: i32, label_id: &str, text: i18n::Id, id: &str| -> [B; 2] {
        let (x, y) = (12 + 255 * (n / 3), 75 + 27 * (n % 3));
        [
            head(label_id, text, id).at(x, y + 3, 194, 13),
            edit(id).numbers().at(x + 200, y, 48, 21).tab(1 + n),
        ]
    };
    let values = [
        value(0, id::MAILBOX_SSID_LABEL, t::MAILBOX_SSID_LABEL, id::MAILBOX_SSID),
        value(1, id::READ_DAYS_LABEL, t::READ_DAYS_LABEL, id::READ_DAYS),
        value(2, id::UNREAD_DAYS_LABEL, t::UNREAD_DAYS_LABEL, id::UNREAD_DAYS),
        value(3, id::MAX_SIZE_LABEL, t::MAX_SIZE_LABEL, id::MAX_SIZE),
        value(4, id::MAX_DAY_LABEL, t::MAX_DAY_LABEL, id::MAX_DAY),
        value(5, id::MAX_TOTAL_LABEL, t::MAX_TOTAL_LABEL, id::MAX_TOTAL),
    ];
    let mailbox = [
        check(id::MAILBOX_ON, tr(t::MAILBOX_ON)).at(12, 12, PAGE, 17).tab(0),
        hint(id::MAILBOX_HINT, t::MAILBOX_HINT).at(12, 35, PAGE, 32).anchors(top),
        head(id::BOARDS_LABEL, t::BOARDS_LABEL, id::BOARDS).at(12, 160, PAGE, 13),
        bars(id::BOARDS, ScrollBars::Vertical).at(12, 179, PAGE, 61).anchors(Anchors::ALL).tab(7),
        hint(id::BOARDS_HINT, t::BOARDS_HINT).at(12, 248, PAGE, 48).anchors(bottom),
        head(id::MAILBOX_GREETING_LABEL, t::MAILBOX_GREETING_LABEL, id::MAILBOX_GREETING)
            .at(12, 305, 248, 13)
            .anchors(anchor::LEFT_BOTTOM),
        prose(id::MAILBOX_GREETING).at(12, 324, 248, 41).anchors(anchor::LEFT_BOTTOM).tab(8),
        head(id::MAILBOX_INFO_LABEL, t::MAILBOX_INFO_LABEL, id::MAILBOX_INFO)
            .at(267, 305, 248, 13)
            .anchors(bottom),
        prose(id::MAILBOX_INFO).at(267, 324, 248, 41).anchors(bottom).tab(9),
    ];
    window(
        id::FORM,
        551,
        443,
        Window {
            caption: tr(t::TITLE),
            border: Border::Resizable,
            buttons: CaptionButtons { minimize: false, help: true, ..Default::default() },
            placement: Placement::CenterOnOwner,
            outer_size: Some((WIDTH, HEIGHT)),
            min_width: WIDTH,
            min_height: HEIGHT,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        tabs(id::PAGES, id::NODE_PAGE).at(6, 6, 539, 403).anchors(Anchors::ALL).tab(0).children([
            tab_page(id::NODE_PAGE, tr(t::NODE_PAGE)).children([
                check(id::RUNNING, tr(t::RUNNING)).at(12, 12, PAGE, 17).tab(0),
                hint(id::RUNNING_HINT, t::RUNNING_HINT).at(12, 35, PAGE, 32).anchors(top),
                label(id::STATUS, tr(t::STATUS))
                    .transparent()
                    .wrap()
                    .at(12, 75, PAGE, 26)
                    .anchors(top),
                head(id::CALL_LABEL, t::CALL_LABEL, id::CALL).at(12, 110, 212, 13),
                edit(id::CALL).at(12, 129, 120, 21).tab(1),
                head(id::SSID_LOW_LABEL, t::SSID_LOW_LABEL, id::SSID_LOW).at(232, 110, 90, 13),
                edit(id::SSID_LOW).numbers().at(232, 129, 60, 21).tab(2),
                head(id::SSID_HIGH_LABEL, t::SSID_HIGH_LABEL, id::SSID_HIGH).at(337, 110, 90, 13),
                edit(id::SSID_HIGH).numbers().at(337, 129, 60, 21).tab(3),
                head(id::TIMEOUT_LABEL, t::TIMEOUT_LABEL, id::TIMEOUT).at(12, 159, 212, 13),
                edit(id::TIMEOUT).numbers().at(12, 178, 60, 21).tab(4),
                head(id::CONNECTS_LABEL, t::CONNECTS_LABEL, id::CONNECTS).at(232, 159, 255, 13),
                edit(id::CONNECTS).numbers().at(232, 178, 60, 21).tab(5),
                head(id::SYSOP_PASSWORD_LABEL, t::SYSOP_PASSWORD_LABEL, id::SYSOP_PASSWORD)
                    .at(12, 208, PAGE, 13),
                ctl(
                    id::SYSOP_PASSWORD,
                    Kind::Edit(Edit { password_char: Some('*'), ..Default::default() }),
                )
                .at(12, 227, 280, 21)
                .tab(6),
                hint(id::SYSOP_PASSWORD_HINT, t::SYSOP_PASSWORD_HINT)
                    .at(12, 254, PAGE, 40)
                    .anchors(top),
            ]),
            tab_page(id::CHANNELS_PAGE, tr(t::CHANNELS_PAGE)).children([
                head(id::PORTS_LABEL, t::PORTS_LABEL, id::PORTS).at(12, 12, PAGE, 13),
                ctl(
                    id::PORTS,
                    Kind::ListView(ListView {
                        columns: vec![
                            column(t::PORTS_COLUMN_1, 50),
                            column(t::PORTS_COLUMN_2, 170),
                            Column {
                                min_width: 230,
                                auto_size: true,
                                ..column(t::PORTS_COLUMN_3, 230)
                            },
                        ],
                        read_only: true,
                        checkboxes: true,
                        row_select: true,
                        hide_selection: false,
                        column_click: false,
                        ..Default::default()
                    }),
                )
                .at(12, 31, PAGE, 161)
                .anchors(Anchors::ALL)
                .tab(0),
                group(id::CHANNEL_GROUP, tr(t::CHANNEL_GROUP))
                    .at(12, 200, PAGE, 95)
                    .anchors(bottom)
                    .tab(1)
                    .children([
                        head(id::NUMBER_LABEL, t::NUMBER_LABEL, id::NUMBER).at(10, 22, 110, 13),
                        edit(id::NUMBER).numbers().at(125, 19, 40, 21).tab(0),
                        check(id::USERS, tr(t::USERS)).at(10, 44, 211, 17).tab(1),
                        check(id::ONLY, tr(t::ONLY)).at(10, 67, 211, 17).tab(2),
                        check(id::FIND, tr(t::FIND)).at(223, 21, 246, 17).tab(3),
                        check(id::NETROM, tr(t::NETROM)).at(223, 44, 246, 17).tab(4),
                        check(id::DAMA, tr(t::DAMA)).at(223, 67, 246, 17).tab(5),
                    ]),
                head(id::SHARED_LABEL, t::SHARED_LABEL, id::SHARED)
                    .at(12, 305, PAGE, 13)
                    .anchors(bottom),
                bars(id::SHARED, ScrollBars::Vertical).at(12, 324, PAGE, 41).anchors(bottom).tab(2),
            ]),
            tab_page(id::LINKS_PAGE, tr(t::LINKS_PAGE)).children([
                head(id::LINKS_LABEL, t::LINKS_LABEL, id::LINKS).at(12, 12, PAGE, 13),
                memo(id::LINKS).at(12, 31, PAGE, 106).anchors(Anchors::ALL).tab(0),
                hint(id::LINKS_HINT, t::LINKS_HINT).at(12, 145, PAGE, 80).anchors(bottom),
                hint(id::LINKS_MARKS, t::LINKS_MARKS).at(12, 233, PAGE, 16).anchors(bottom),
                label(id::LINKS_MARKS_SIGNS, MARKS.into())
                    .transparent()
                    .no_accel()
                    .at(12, 250, 14, 114)
                    .anchors(anchor::LEFT_BOTTOM),
                hint(id::LINKS_MARKS_TEXTS, t::LINKS_MARKS_TEXTS)
                    .at(32, 250, PAGE - 20, 114)
                    .anchors(bottom),
            ]),
            tab_page(id::NET_PAGE, tr(t::NET_PAGE)).children([
                group(id::NETROM_GROUP, tr(t::NETROM_GROUP))
                    .at(12, 12, PAGE, 74)
                    .anchors(top)
                    .tab(0)
                    .children([
                        head(id::ALIAS_LABEL, t::ALIAS_LABEL, id::ALIAS).at(10, 20, 205, 13),
                        edit(id::ALIAS).at(10, 39, 100, 21).tab(0),
                        head(id::NODES_MINUTES_LABEL, t::NODES_MINUTES_LABEL, id::NODES_MINUTES)
                            .at(220, 20, 245, 13),
                        edit(id::NODES_MINUTES).numbers().at(220, 39, 60, 21).tab(1),
                    ]),
                group(id::FLEXNET_GROUP, tr(t::FLEXNET_GROUP))
                    .at(12, 96, PAGE, 74)
                    .anchors(top)
                    .tab(1)
                    .children([
                        head(id::HORIZON_LABEL, t::HORIZON_LABEL, id::HORIZON).at(
                            10,
                            20,
                            PAGE - 20,
                            13,
                        ),
                        edit(id::HORIZON).numbers().at(10, 39, 60, 21).tab(0),
                    ]),
                head(id::SEARCH_LABEL, t::SEARCH_LABEL, id::SEARCH).at(12, 180, PAGE, 13),
                memo(id::SEARCH).at(12, 199, PAGE, 120).anchors(Anchors::ALL).tab(2),
                hint(id::SEARCH_HINT, t::SEARCH_HINT).at(12, 327, PAGE, 34).anchors(bottom),
            ]),
            tab_page(id::CONVERS_PAGE, tr(t::CONVERS_PAGE)).children([
                hint(id::CONVERS_HINT, t::CONVERS_HINT).at(12, 12, PAGE, 48).anchors(top),
                head(id::CONVERS_LINKS_LABEL, t::CONVERS_LINKS_LABEL, id::CONVERS_LINKS)
                    .at(12, 70, PAGE, 13),
                memo(id::CONVERS_LINKS).at(12, 89, PAGE, 204).anchors(Anchors::ALL).tab(0),
                hint(id::CONVERS_LINKS_HINT, t::CONVERS_LINKS_HINT)
                    .at(12, 303, PAGE, 60)
                    .anchors(bottom),
            ]),
            tab_page(id::MAILBOX_PAGE, tr(t::MAILBOX_PAGE))
                .children(values.into_iter().flatten().chain(mailbox)),
            tab_page(id::TEXTS_PAGE, tr(t::TEXTS_PAGE)).children(texts.into_iter().flatten()),
            tab_page(id::COMMANDS_PAGE, tr(t::COMMANDS_PAGE)).children([
                head(id::COMMANDS_LABEL, t::COMMANDS_LABEL, id::COMMANDS).at(12, 12, PAGE, 13),
                memo(id::COMMANDS).at(12, 31, PAGE, 246).anchors(Anchors::ALL).tab(0),
                hint(id::COMMANDS_HINT, t::COMMANDS_HINT).at(12, 287, PAGE, 76).anchors(bottom),
            ]),
            tab_page(id::BLOCKED_PAGE, tr(t::BLOCKED_PAGE)).children([
                head(id::BLOCKED_LABEL, t::BLOCKED_LABEL, id::BLOCKED).at(12, 12, PAGE, 13),
                memo(id::BLOCKED).at(12, 31, PAGE, 262).anchors(Anchors::ALL).tab(0),
                hint(id::BLOCKED_HINT, t::BLOCKED_HINT).at(12, 303, PAGE, 60).anchors(bottom),
            ]),
        ]),
        // (the program closes the window: without a callsign it stays)
        ctl(
            id::OK,
            Kind::Button(Button { caption: tr(t::OK), default: true, ..Default::default() }),
        )
        .at(382, 414, 79, 23)
        .anchors(anchor::RIGHT_BOTTOM)
        .tab(1),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(466, 414, 79, 23)
            .anchors(anchor::RIGHT_BOTTOM)
            .tab(2)
            .no_tab_stop(),
    ])
    .finish(fonts)
}
