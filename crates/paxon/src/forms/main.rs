//! The main window: menus, toolbars, consoles, input and status bar.

use super::dsl::{VK_DELETE, action, anchor, ctl, ctrl, item, key, label, separator, window};
use i18n::Language;
use i18n::form::main as t;
use widgets::form::Align;
use widgets::status_mark::{StatusMark, Symbol};
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb, color};

/// The band over the consoles (a light yellow, as a notice; mirrored in the dark).
pub const LINK_BAND_COLOR: Rgb = Rgb::new(255, 244, 206);

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "main";
    pub const BOX_READ: &str = "box_read";
    pub const BOX_ERASE: &str = "box_erase";
    pub const BOX_UNCHECK: &str = "box_uncheck";
    pub const BOX_RUN: &str = "box_run";
    pub const CONNECT: &str = "connect";
    pub const DISCONNECT: &str = "disconnect";
    pub const BEACON: &str = "beacon";
    pub const DEVICE_SETTINGS: &str = "device_settings";
    pub const CLEAR_CONSOLE: &str = "clear_console";
    pub const COPY: &str = "copy";
    pub const CUT: &str = "cut";
    pub const DELETE: &str = "delete";
    pub const PASTE: &str = "paste";
    pub const SELECT_ALL: &str = "select_all";
    pub const FIND: &str = "find";
    pub const FIND_NEXT: &str = "find_next";
    pub const LINK_INSPECTOR: &str = "link_inspector";
    pub const FOLLOW_CONNECTION: &str = "follow_connection";
    /// The window of PaxNet (its item shows only with a node).
    pub const NODE_VIEW: &str = "node_view";
    pub const RADIO_VIEW: &str = "radio_view";
    pub const MODEM_VIEW: &str = "modem_view";
    pub const WATERFALL: &str = "waterfall";
    pub const NODE_SETTINGS: &str = "node_settings";
    pub const PING: &str = "ping";
    pub const HEARD_CONNECT: &str = "heard_connect";
    /// The monitor's menu: the connection of the frame at the caret.
    pub const FOLLOW_THIS: &str = "follow_this";
    pub const RECORD_MONITOR: &str = "record_monitor";
    pub const BACKUP: &str = "backup";
    pub const EXIT: &str = "exit";
    pub const CORE_CONNECTION: &str = "core_connection";
    pub const REMOTE_ACCESS: &str = "remote_access";
    pub const CORE_FILES: &str = "core_files";
    pub const CORE_UPDATE: &str = "core_update";
    pub const CORE_STOP: &str = "core_stop";
    /// The core switcher's list, Manage...: the favourites (not in Paxon 3).
    pub const CORE_FAVORITES: &str = "core_favorites";
    pub const HANDBOOK: &str = "handbook";
    pub const WEBSITE: &str = "website";
    pub const INFO: &str = "info";
    pub const CHECK_UPDATES: &str = "check_updates";
    pub const HINT: &str = "hint";
    pub const LANGUAGE: &str = "language";
    pub const LOCAL_ECHO: &str = "local_echo";
    /// The character set of the connection (not in Paxon 3).
    pub const CHARSET_AUTO: &str = "charset_auto";
    pub const CHARSET_LATIN1: &str = "charset_latin1";
    pub const CHARSET_UTF8: &str = "charset_utf8";
    pub const MACROS: &str = "macros";
    pub const CHANGEOVER: &str = "changeover";
    pub const BREAKIN: &str = "breakin";
    pub const SEND: &str = "send";
    pub const SAVE: &str = "save";
    pub const SETTINGS: &str = "settings";
    pub const STATIONS: &str = "stations";
    pub const ADD_STATIONS: &str = "add_stations";
    pub const STOP: &str = "stop";
    pub const TOOLBAR_NO_TEXT: &str = "toolbar_no_text";
    pub const TOOLBAR_TEXT_RIGHT: &str = "toolbar_text_right";
    pub const TOOLBAR_TEXT_BOTTOM: &str = "toolbar_text_bottom";
    pub const CLIENT: &str = "client";
    /// The band over the consoles while the connection to the core on another computer is
    /// lost, with its text and buttons.
    pub const LINK_BAND: &str = "link_band";
    pub const LINK_BAND_TEXT: &str = "link_band_text";
    pub const LINK_BAND_RETRY: &str = "link_band_retry";
    pub const LINK_BAND_HERE: &str = "link_band_here";
    /// The band that asks whether to look for new versions, until it is answered, with its
    /// texts and buttons.
    pub const UPDATE_BAND: &str = "update_band";
    pub const UPDATE_BAND_ASK: &str = "update_band_ask";
    pub const UPDATE_BAND_NOTE: &str = "update_band_note";
    pub const UPDATE_BAND_YES: &str = "update_band_yes";
    pub const UPDATE_BAND_NO: &str = "update_band_no";
    pub const OUTPUT: &str = "output";
    pub const INPUT: &str = "input";
    pub const GUTTER: &str = "gutter";
    pub const GUTTER_LINE: &str = "gutter_line";
    pub const MONITOR: &str = "monitor";
    /// The stations heard, in the place of the monitor while its console is above.
    pub const HEARD: &str = "heard";
    pub const CHANNEL_SPLITTER: &str = "channel_splitter";
    pub const CHANNEL_SPLITTER_CORNER: &str = "channel_splitter_corner";
    pub const CHANNEL_SPLITTER_BAR: &str = "channel_splitter_bar";
    pub const CHANNEL_DOCK: &str = "channel_dock";
    pub const CHANNEL_BAR: &str = "channel_bar";
    pub const INPUT_SPLITTER: &str = "input_splitter";
    pub const INPUT_SPLITTER_BAR: &str = "input_splitter_bar";
    pub const INPUT_SPLITTER_CORNER: &str = "input_splitter_corner";
    pub const TOP_DOCK: &str = "top_dock";
    pub const MENU_BAR: &str = "menu_bar";
    pub const FILE_MENU: &str = "file_menu";
    pub const SEND_ITEM: &str = "send_item";
    pub const SAVE_ITEM: &str = "save_item";
    pub const STOP_ITEM: &str = "stop_item";
    pub const FILE_SEPARATOR_1: &str = "file_separator_1";
    pub const FILE_SEPARATOR_2: &str = "file_separator_2";
    pub const EXIT_ITEM: &str = "exit_item";
    pub const CORE_CONNECTION_ITEM: &str = "core_connection_item";
    pub const REMOTE_ACCESS_ITEM: &str = "remote_access_item";
    pub const CORE_FILES_ITEM: &str = "core_files_item";
    pub const CORE_UPDATE_ITEM: &str = "core_update_item";
    /// The core switcher at the right end of the menu bar (not in Paxon 3): the core's
    /// symbol and short name, its list the cores, this computer's first, then the favourites
    /// (`FAVORITE_ITEM` and their index).
    pub const CORE_MENU: &str = "core_menu";
    pub const CORE_LOCAL_ITEM: &str = "core_local_item";
    pub const FAVORITE_ITEM: &str = "core_favorite_";
    pub const CORE_MENU_SEPARATOR: &str = "core_menu_separator";
    pub const CORE_FAVORITES_ITEM: &str = "core_favorites_item";
    pub const CONNECTION_MENU: &str = "connection_menu";
    pub const CONNECT_ITEM: &str = "connect_item";
    pub const DISCONNECT_ITEM: &str = "disconnect_item";
    pub const CONNECTION_SEPARATOR_1: &str = "connection_separator_1";
    pub const LOCAL_ECHO_ITEM: &str = "local_echo_item";
    pub const BEACON_ITEM: &str = "beacon_item";
    pub const CHARSET_MENU: &str = "charset_menu";
    pub const CHARSET_AUTO_ITEM: &str = "charset_auto_item";
    pub const CHARSET_LATIN1_ITEM: &str = "charset_latin1_item";
    pub const CHARSET_UTF8_ITEM: &str = "charset_utf8_item";
    pub const CONNECTION_SEPARATOR_2: &str = "connection_separator_2";
    pub const PACTOR_MENU: &str = "pactor_menu";
    pub const CHANGEOVER_ITEM: &str = "changeover_item";
    pub const BREAKIN_ITEM: &str = "breakin_item";
    pub const EDIT_MENU: &str = "edit_menu";
    pub const CUT_ITEM: &str = "cut_item";
    pub const COPY_ITEM: &str = "copy_item";
    pub const PASTE_ITEM: &str = "paste_item";
    pub const DELETE_ITEM: &str = "delete_item";
    pub const EDIT_SEPARATOR: &str = "edit_separator";
    pub const CLEAR_CONSOLE_ITEM: &str = "clear_console_item";
    pub const FIND_ITEM: &str = "find_item";
    pub const FIND_NEXT_ITEM: &str = "find_next_item";
    pub const FIND_SEPARATOR: &str = "find_separator";
    pub const LINK_INSPECTOR_ITEM: &str = "link_inspector_item";
    pub const FOLLOW_CONNECTION_ITEM: &str = "follow_connection_item";
    pub const NODE_VIEW_ITEM: &str = "node_view_item";
    pub const RADIO_VIEW_ITEM: &str = "radio_view_item";
    pub const MODEM_VIEW_ITEM: &str = "modem_view_item";
    pub const WATERFALL_ITEM: &str = "waterfall_item";
    pub const RECORD_MONITOR_ITEM: &str = "record_monitor_item";
    pub const BACKUP_ITEM: &str = "backup_item";
    pub const VIEW_MENU: &str = "view_menu";
    pub const TOOLBAR_MENU: &str = "toolbar_menu";
    pub const TOOLBAR_NO_TEXT_ITEM: &str = "toolbar_no_text_item";
    pub const TOOLBAR_TEXT_RIGHT_ITEM: &str = "toolbar_text_right_item";
    pub const TOOLBAR_TEXT_BOTTOM_ITEM: &str = "toolbar_text_bottom_item";
    pub const TOOLS_MENU: &str = "tools_menu";
    pub const SETTINGS_ITEM: &str = "settings_item";
    pub const NODE_SETTINGS_ITEM: &str = "node_settings_item";
    pub const PING_ITEM: &str = "ping_item";
    pub const LANGUAGE_ITEM: &str = "language_item";
    pub const STATIONS_ITEM: &str = "stations_item";
    pub const INFO_MENU: &str = "info_menu";
    pub const HANDBOOK_ITEM: &str = "handbook_item";
    pub const WEBSITE_ITEM: &str = "website_item";
    pub const INFO_ITEM: &str = "info_item";
    pub const CHECK_UPDATES_ITEM: &str = "check_updates_item";
    pub const TOOLBAR: &str = "toolbar";
    pub const CONNECT_BUTTON: &str = "connect_button";
    pub const DISCONNECT_BUTTON: &str = "disconnect_button";
    pub const TOOLBAR_SEPARATOR_1: &str = "toolbar_separator_1";
    pub const SEND_BUTTON: &str = "send_button";
    pub const SAVE_BUTTON: &str = "save_button";
    pub const STOP_BUTTON: &str = "stop_button";
    pub const TOOLBAR_SEPARATOR_2: &str = "toolbar_separator_2";
    pub const SETTINGS_BUTTON: &str = "settings_button";
    pub const NODE_SETTINGS_BUTTON: &str = "node_settings_button";
    pub const STATIONS_BUTTON: &str = "stations_button";
    pub const STATUS_BAR: &str = "status_bar";
    pub const PROGRESS: &str = "progress";
    pub const PROGRESS_TEXT: &str = "progress_text";
    /// The radio ports right of the core switcher, at the end of the menu bar (not in
    /// Paxon 3): whether all are ready; a click opens the settings on the
    /// devices' page.
    pub const PORTS_ITEM: &str = "ports_item";
    /// Left of the core switcher while beacons repeat: a click opens Connection › Beacon.
    pub const BEACON_MARK: &str = "beacon_mark";
    /// Left of the core switcher once a new version was found, or while the core on another
    /// computer is older than the window: the number of the version, drawn as the
    /// channel chosen (checked); a click installs it (`updates.rs`).
    pub const UPDATE_BUTTON: &str = "update_button";
    pub const CHANNEL_IMAGES: &str = "channel_images";
    pub const TOOLBAR_IMAGES: &str = "toolbar_images";
    pub const GUTTER_IMAGES: &str = "gutter_images";

    // Added at run time.
    /// The console of a channel (0: the monitor), its input line and its button on the
    /// channel bar: the prefix and the channel number in two digits.
    pub const CONSOLE_PREFIX: &str = "console_";
    pub const INPUT_LINE_PREFIX: &str = "input_line_";
    pub const CHANNEL_BUTTON_PREFIX: &str = "channel_button_";
    /// The console in the output panel that shows the monitor while channel 0 is active.
    pub const MONITOR_VIEW: &str = "monitor_view";
    pub const CHANNEL_POPUP: &str = "channel_popup";
    pub const BOX_SEPARATOR: &str = "box_separator";

    pub fn console(no: usize) -> String {
        format!("{CONSOLE_PREFIX}{no:02}")
    }

    pub fn input_line(no: usize) -> String {
        format!("{INPUT_LINE_PREFIX}{no:02}")
    }

    pub fn channel_button(no: usize) -> String {
        format!("{CHANNEL_BUTTON_PREFIX}{no:02}")
    }
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    // the devices' symbol before the core has told any
    let no_devices = tr(i18n::main::HINT_NO_DEVICES).trim_end_matches('|').to_string();
    let column = |caption, width| Column { caption: tr(caption), width, ..Default::default() };
    let heard = ctl(
        id::HEARD,
        Kind::ListView(ListView {
            columns: vec![
                column(t::HEARD_COLUMN_1, 80),
                column(t::HEARD_COLUMN_2, 130),
                column(t::HEARD_COLUMN_3, 120),
                // the path takes what a wider window gives
                Column { min_width: 120, auto_size: true, ..column(t::HEARD_COLUMN_4, 120) },
                column(t::HEARD_COLUMN_5, 60),
                column(t::HEARD_COLUMN_6, 130),
            ],
            read_only: true,
            row_select: true,
            hide_selection: false,
            double_click_events: true,
            ..Default::default()
        }),
    )
    .at(0, 0, 563, 32)
    .align(Align::Fill)
    .tab(1)
    .hidden();
    window(
        id::FORM,
        581,
        300,
        Window {
            caption: "...".into(),
            placement: Placement::CenterOnScreen,
            key_preview: true,
            active_control: Some(id::INPUT.into()),
            border_width: 3,
            actions: vec![
                Action { image_index: Some(18), ..action(id::BOX_READ, tr(t::BOX_READ)) },
                Action { image_index: Some(19), ..action(id::BOX_ERASE, tr(t::BOX_ERASE)) },
                Action { image_index: Some(17), ..action(id::BOX_UNCHECK, tr(t::BOX_UNCHECK)) },
                Action { image_index: Some(20), ..action(id::BOX_RUN, tr(t::BOX_RUN)) },
                Action {
                    hint: tr(t::CONNECT_HINT),
                    image_index: Some(0),
                    ..action(id::CONNECT, tr(t::CONNECT))
                },
                Action {
                    hint: tr(t::DISCONNECT_HINT),
                    image_index: Some(1),
                    ..action(id::DISCONNECT, tr(t::DISCONNECT))
                },
                action(id::DEVICE_SETTINGS, tr(i18n::form::devices::TITLE)),
                action(id::CLEAR_CONSOLE, tr(t::CLEAR_CONSOLE)),
                Action {
                    shortcut: ctrl(b'C'),
                    image_index: Some(14),
                    ..action(id::COPY, tr(t::COPY))
                },
                Action {
                    shortcut: ctrl(b'X'),
                    image_index: Some(13),
                    ..action(id::CUT, tr(t::CUT))
                },
                Action {
                    shortcut: key(VK_DELETE),
                    image_index: Some(16),
                    ..action(id::DELETE, tr(t::DELETE))
                },
                Action {
                    shortcut: ctrl(b'V'),
                    image_index: Some(15),
                    ..action(id::PASTE, tr(t::PASTE))
                },
                Action {
                    enabled: false,
                    shortcut: ctrl(b'A'),
                    ..action(id::SELECT_ALL, tr(t::SELECT_ALL))
                },
                Action { shortcut: ctrl(b'F'), ..action(id::FIND, tr(t::FIND)) },
                Action { shortcut: ctrl(b'G'), ..action(id::FIND_NEXT, tr(t::FIND_NEXT)) },
                action(id::LINK_INSPECTOR, tr(t::LINK_INSPECTOR)),
                action(id::FOLLOW_CONNECTION, tr(t::FOLLOW_CONNECTION)),
                action(id::NODE_VIEW, tr(t::NODE_VIEW)),
                action(id::RADIO_VIEW, tr(t::RADIO_VIEW)),
                action(id::MODEM_VIEW, tr(t::MODEM_VIEW)),
                action(id::WATERFALL, tr(t::WATERFALL)),
                Action { image_index: Some(21), ..action(id::NODE_SETTINGS, tr(t::NODE_SETTINGS)) },
                action(id::PING, tr(t::PING)),
                Action { image_index: Some(0), ..action(id::HEARD_CONNECT, tr(t::CONNECT_ITEM)) },
                action(id::FOLLOW_THIS, tr(t::FOLLOW_CONNECTION)),
                action(id::RECORD_MONITOR, tr(t::RECORD_MONITOR)),
                action(id::BACKUP, tr(t::BACKUP)),
                action(id::EXIT, tr(t::EXIT)),
                action(id::CORE_CONNECTION, tr(t::CORE_CONNECTION)),
                action(id::REMOTE_ACCESS, tr(t::REMOTE_ACCESS)),
                // only with a core of its own, on another computer for its files (enabled by
                // the program)
                Action { enabled: false, ..action(id::CORE_FILES, tr(t::CORE_FILES)) },
                Action { enabled: false, ..action(id::CORE_UPDATE, tr(t::CORE_UPDATE)) },
                Action { enabled: false, ..action(id::CORE_STOP, tr(t::CORE_STOP)) },
                action(id::CORE_FAVORITES, tr(t::CORE_FAVORITES)),
                action(id::HANDBOOK, tr(t::HANDBOOK)),
                action(id::WEBSITE, tr(t::WEBSITE)),
                action(id::INFO, tr(t::INFO)),
                action(id::CHECK_UPDATES, tr(t::CHECK_UPDATES)),
                Action { name: id::HINT.into(), shortcut: ctrl(b'H'), ..Default::default() },
                Action { image_index: Some(6), ..action(id::LANGUAGE, tr(t::LANGUAGE)) },
                Action {
                    enabled: false,
                    shortcut: ctrl(b'E'),
                    ..action(id::LOCAL_ECHO, tr(t::LOCAL_ECHO))
                },
                Action {
                    enabled: false,
                    group: 23,
                    ..action(id::CHARSET_AUTO, tr(t::CHARSET_AUTO))
                },
                Action {
                    enabled: false,
                    group: 23,
                    ..action(id::CHARSET_LATIN1, tr(t::CHARSET_LATIN1))
                },
                Action {
                    enabled: false,
                    group: 23,
                    ..action(id::CHARSET_UTF8, tr(t::CHARSET_UTF8))
                },
                action(id::MACROS, tr(t::MACROS)),
                Action {
                    enabled: false,
                    shortcut: ctrl(b'Y'),
                    ..action(id::CHANGEOVER, tr(t::CHANGEOVER))
                },
                Action {
                    enabled: false,
                    shortcut: ctrl(b'B'),
                    ..action(id::BREAKIN, tr(t::BREAKIN))
                },
                Action { image_index: Some(2), ..action(id::SEND, tr(t::SEND)) },
                Action { image_index: Some(3), ..action(id::SAVE, tr(t::SAVE)) },
                Action { image_index: Some(5), ..action(id::SETTINGS, tr(t::SETTINGS)) },
                Action { image_index: Some(11), ..action(id::STATIONS, tr(t::STATIONS)) },
                action(id::ADD_STATIONS, tr(t::ADD_STATIONS)),
                Action { image_index: Some(10), ..action(id::STOP, tr(t::STOP)) },
                Action {
                    auto_check: true,
                    group: 22,
                    ..action(id::TOOLBAR_NO_TEXT, tr(t::TOOLBAR_NO_TEXT))
                },
                Action {
                    auto_check: true,
                    group: 22,
                    ..action(id::TOOLBAR_TEXT_RIGHT, tr(t::TOOLBAR_TEXT_RIGHT))
                },
                Action {
                    auto_check: true,
                    group: 22,
                    ..action(id::TOOLBAR_TEXT_BOTTOM, tr(t::TOOLBAR_TEXT_BOTTOM))
                },
            ],
            ..Default::default()
        },
    )
    // not in Paxon 3: the bars, splitters and status bar (all that takes the
    // window's colour) in the bars' grey, the dialogs' as well
    .color(widgets::toolbar::TOOLBAR_COLOR)
    .children([
        ctl(
            id::CLIENT,
            Kind::Panel(Panel {
                outer_edge: Edge::None,
                no_paint: true,
                resize_events: true,
                ..Default::default()
            }),
        )
        .at(9, 50, 563, 221)
        .align(Align::Fill)
        .tab(0)
        .children([
            // not in Paxon 3: shown while the core on another computer is not reached
            ctl(
                id::LINK_BAND,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    inherit_background: false,
                    ..Default::default()
                }),
            )
            .at(0, 0, 563, 31)
            .align(Align::Top)
            .color(LINK_BAND_COLOR)
            .hidden()
            .tab(5)
            .children([
                label(id::LINK_BAND_TEXT, String::new())
                    .transparent()
                    .at(8, 9, 177, 13)
                    .anchors(anchor::LEFT_TOP_RIGHT),
                ctl(
                    id::LINK_BAND_RETRY,
                    Kind::Button(Button { caption: tr(t::LINK_BAND_RETRY), ..Default::default() }),
                )
                .at(193, 4, 170, 23)
                .anchors(anchor::TOP_RIGHT)
                .tab(0),
                ctl(
                    id::LINK_BAND_HERE,
                    Kind::Button(Button { caption: tr(t::LINK_BAND_HERE), ..Default::default() }),
                )
                .at(369, 4, 190, 23)
                .anchors(anchor::TOP_RIGHT)
                .tab(1),
            ]),
            // not in Paxon 3: shown until the question is answered. (The texts leave room for
            // a window a little narrower than this one.)
            ctl(
                id::UPDATE_BAND,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    inherit_background: false,
                    ..Default::default()
                }),
            )
            .at(0, 31, 563, 41)
            .align(Align::Top)
            .color(LINK_BAND_COLOR)
            .hidden()
            .tab(6)
            .children([
                label(id::UPDATE_BAND_ASK, tr(t::UPDATE_BAND_ASK))
                    .transparent()
                    .at(8, 4, 375, 16)
                    .anchors(anchor::LEFT_TOP_RIGHT),
                label(id::UPDATE_BAND_NOTE, tr(t::UPDATE_BAND_NOTE))
                    .transparent()
                    .at(8, 21, 375, 16)
                    .anchors(anchor::LEFT_TOP_RIGHT),
                ctl(
                    id::UPDATE_BAND_YES,
                    Kind::Button(Button { caption: tr(t::UPDATE_BAND_YES), ..Default::default() }),
                )
                .at(423, 9, 64, 23)
                .anchors(anchor::TOP_RIGHT)
                .tab(0),
                ctl(
                    id::UPDATE_BAND_NO,
                    Kind::Button(Button { caption: tr(t::UPDATE_BAND_NO), ..Default::default() }),
                )
                .at(493, 9, 64, 23)
                .anchors(anchor::TOP_RIGHT)
                .tab(1),
            ]),
            ctl(
                id::OUTPUT,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    no_paint: true,
                    ..Default::default()
                }),
            )
            .at(0, 0, 563, 128)
            .align(Align::Fill)
            .color(color::WINDOW)
            .tab(1),
            ctl(
                id::INPUT,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    no_paint: true,
                    ..Default::default()
                }),
            )
            .at(0, 132, 563, 32)
            .align(Align::Bottom)
            .color(color::WINDOW)
            .tab(0)
            .children([ctl(
                id::GUTTER,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    inherit_background: false,
                    ..Default::default()
                }),
            )
            .at(0, 0, 15, 28)
            .align(Align::Left)
            .color(color::DK_SHADOW)
            .tab(0)
            .cursor(Cursor::Arrow)
            .children([ctl(
                id::GUTTER_LINE,
                Kind::Shape(Shape {
                    fill: Some(color::WINDOW),
                    pen: Rgb::new(128, 128, 128),
                    pen_width: 1,
                }),
            )
            .at(14, 0, 1, 28)
            .align(Align::Right)])]),
            ctl(
                id::MONITOR,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    ..Default::default()
                }),
            )
            .at(0, 189, 563, 32)
            .align(Align::Bottom)
            .color(color::WINDOW)
            .tab(2)
            .children([heard]),
            ctl(
                id::CHANNEL_SPLITTER,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    inherit_background: false,
                    no_paint: true,
                    resize_events: true,
                    fit_dock: true,
                    ..Default::default()
                }),
            )
            .at(0, 164, 563, 25)
            .align(Align::Bottom)
            .tab(4)
            .cursor(Cursor::SizeNS)
            .children([
                ctl(
                    id::CHANNEL_SPLITTER_CORNER,
                    Kind::Panel(Panel {
                        outer_edge: Edge::None,
                        inherit_background: false,
                        ..Default::default()
                    }),
                )
                .at(548, 0, 15, 25)
                .align(Align::Right)
                .tab(0)
                .mouse_events()
                .cursor(Cursor::SizeNS),
                ctl(
                    id::CHANNEL_SPLITTER_BAR,
                    Kind::Panel(Panel {
                        outer_edge: Edge::None,
                        inherit_background: false,
                        ..Default::default()
                    }),
                )
                .at(0, 0, 548, 25)
                .align(Align::Fill)
                .tab(1)
                .mouse_events()
                .cursor(Cursor::SizeNS)
                .children([ctl(
                    id::CHANNEL_DOCK,
                    Kind::Dock(vec![Toolbar {
                        name: id::CHANNEL_BAR.into(),
                        caption: tr(t::CHANNEL_BAR),
                        images: Some(id::CHANNEL_IMAGES.into()),
                        shrink: Shrink::Wrap,
                        show_hint: Some(true),
                        ..Default::default()
                    }]),
                )
                .at(0, 0, 548, 26)
                .mouse_events()
                .cursor(Cursor::SizeNS)]),
            ]),
            ctl(
                id::INPUT_SPLITTER,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    inherit_background: false,
                    no_paint: true,
                    resize_events: true,
                    ..Default::default()
                }),
            )
            .at(0, 128, 563, 4)
            .align(Align::Bottom)
            .tab(3)
            .cursor(Cursor::SizeNS)
            .children([
                ctl(
                    id::INPUT_SPLITTER_BAR,
                    Kind::Panel(Panel {
                        outer_edge: Edge::None,
                        inherit_background: false,
                        ..Default::default()
                    }),
                )
                .at(0, 0, 548, 4)
                .align(Align::Fill)
                .tab(0)
                .mouse_events()
                .cursor(Cursor::SizeNS),
                ctl(
                    id::INPUT_SPLITTER_CORNER,
                    Kind::Panel(Panel {
                        outer_edge: Edge::None,
                        inherit_background: false,
                        ..Default::default()
                    }),
                )
                .at(548, 0, 15, 4)
                .align(Align::Right)
                .tab(1)
                .mouse_events()
                .cursor(Cursor::SizeNS),
            ]),
        ]),
        ctl(
            id::TOP_DOCK,
            Kind::Dock(vec![
                Toolbar {
                    name: id::MENU_BAR.into(),
                    caption: tr(t::MENU_BAR),
                    stretch: true,
                    menu_bar: true,
                    shrink: Shrink::Wrap,
                    images: Some(id::TOOLBAR_IMAGES.into()),
                    items: vec![
                        MenuItem {
                            submenu: Some(vec![
                                MenuItem {
                                    image_index: Some(2),
                                    action: Some(id::SEND.into()),
                                    ..item(id::SEND_ITEM, tr(t::SEND))
                                },
                                MenuItem {
                                    image_index: Some(3),
                                    action: Some(id::SAVE.into()),
                                    ..item(id::SAVE_ITEM, tr(t::SAVE))
                                },
                                MenuItem {
                                    image_index: Some(10),
                                    action: Some(id::STOP.into()),
                                    ..item(id::STOP_ITEM, tr(t::STOP))
                                },
                                MenuItem {
                                    action: Some(id::RECORD_MONITOR.into()),
                                    ..item(id::RECORD_MONITOR_ITEM, tr(t::RECORD_MONITOR))
                                },
                                separator(id::FILE_SEPARATOR_1),
                                // only while a core on another computer is active
                                MenuItem {
                                    visible: false,
                                    action: Some(id::CORE_FILES.into()),
                                    ..item(id::CORE_FILES_ITEM, tr(t::CORE_FILES))
                                },
                                MenuItem {
                                    action: Some(id::BACKUP.into()),
                                    ..item(id::BACKUP_ITEM, tr(t::BACKUP))
                                },
                                separator(id::FILE_SEPARATOR_2),
                                MenuItem {
                                    action: Some(id::EXIT.into()),
                                    ..item(id::EXIT_ITEM, tr(t::EXIT))
                                },
                            ]),
                            ..item(id::FILE_MENU, tr(t::FILE_MENU))
                        },
                        MenuItem {
                            submenu: Some(vec![
                                MenuItem {
                                    hint: tr(t::CONNECT_HINT),
                                    image_index: Some(0),
                                    action: Some(id::CONNECT.into()),
                                    ..item(id::CONNECT_ITEM, tr(t::CONNECT_ITEM))
                                },
                                MenuItem {
                                    hint: tr(t::DISCONNECT_HINT),
                                    image_index: Some(1),
                                    action: Some(id::DISCONNECT.into()),
                                    ..item(id::DISCONNECT_ITEM, tr(t::DISCONNECT))
                                },
                                MenuItem {
                                    action: Some(id::BEACON.into()),
                                    ..item(id::BEACON_ITEM, tr(t::BEACON))
                                },
                                separator(id::CONNECTION_SEPARATOR_1),
                                MenuItem {
                                    enabled: false,
                                    shortcut: ctrl(b'E'),
                                    action: Some(id::LOCAL_ECHO.into()),
                                    ..item(id::LOCAL_ECHO_ITEM, tr(t::LOCAL_ECHO))
                                },
                                MenuItem {
                                    enabled: false,
                                    submenu: Some(vec![
                                        MenuItem {
                                            enabled: false,
                                            group: 2,
                                            action: Some(id::CHARSET_AUTO.into()),
                                            ..item(id::CHARSET_AUTO_ITEM, tr(t::CHARSET_AUTO))
                                        },
                                        MenuItem {
                                            enabled: false,
                                            group: 2,
                                            action: Some(id::CHARSET_LATIN1.into()),
                                            ..item(id::CHARSET_LATIN1_ITEM, tr(t::CHARSET_LATIN1))
                                        },
                                        MenuItem {
                                            enabled: false,
                                            group: 2,
                                            action: Some(id::CHARSET_UTF8.into()),
                                            ..item(id::CHARSET_UTF8_ITEM, tr(t::CHARSET_UTF8))
                                        },
                                    ]),
                                    ..item(id::CHARSET_MENU, tr(t::CHARSET_MENU))
                                },
                                separator(id::CONNECTION_SEPARATOR_2),
                                MenuItem {
                                    submenu: Some(vec![
                                        MenuItem {
                                            enabled: false,
                                            shortcut: ctrl(b'Y'),
                                            action: Some(id::CHANGEOVER.into()),
                                            ..item(id::CHANGEOVER_ITEM, tr(t::CHANGEOVER))
                                        },
                                        MenuItem {
                                            enabled: false,
                                            shortcut: ctrl(b'B'),
                                            action: Some(id::BREAKIN.into()),
                                            ..item(id::BREAKIN_ITEM, tr(t::BREAKIN))
                                        },
                                    ]),
                                    ..item(id::PACTOR_MENU, tr(t::PACTOR_MENU))
                                },
                            ]),
                            ..item(id::CONNECTION_MENU, tr(t::CONNECTION_MENU))
                        },
                        MenuItem {
                            submenu: Some(vec![
                                MenuItem {
                                    shortcut: ctrl(b'X'),
                                    image_index: Some(13),
                                    action: Some(id::CUT.into()),
                                    ..item(id::CUT_ITEM, tr(t::CUT))
                                },
                                MenuItem {
                                    shortcut: ctrl(b'C'),
                                    image_index: Some(14),
                                    action: Some(id::COPY.into()),
                                    ..item(id::COPY_ITEM, tr(t::COPY))
                                },
                                MenuItem {
                                    shortcut: ctrl(b'V'),
                                    image_index: Some(15),
                                    action: Some(id::PASTE.into()),
                                    ..item(id::PASTE_ITEM, tr(t::PASTE))
                                },
                                MenuItem {
                                    shortcut: key(VK_DELETE),
                                    image_index: Some(16),
                                    action: Some(id::DELETE.into()),
                                    ..item(id::DELETE_ITEM, tr(t::DELETE))
                                },
                                separator(id::EDIT_SEPARATOR),
                                MenuItem {
                                    shortcut: ctrl(b'F'),
                                    action: Some(id::FIND.into()),
                                    ..item(id::FIND_ITEM, tr(t::FIND))
                                },
                                MenuItem {
                                    shortcut: ctrl(b'G'),
                                    action: Some(id::FIND_NEXT.into()),
                                    ..item(id::FIND_NEXT_ITEM, tr(t::FIND_NEXT))
                                },
                                separator(id::FIND_SEPARATOR),
                                MenuItem {
                                    action: Some(id::CLEAR_CONSOLE.into()),
                                    ..item(id::CLEAR_CONSOLE_ITEM, tr(t::CLEAR_CONSOLE))
                                },
                            ]),
                            ..item(id::EDIT_MENU, tr(t::EDIT_MENU))
                        },
                        MenuItem {
                            submenu: Some(vec![
                                MenuItem {
                                    action: Some(id::LINK_INSPECTOR.into()),
                                    ..item(id::LINK_INSPECTOR_ITEM, tr(t::LINK_INSPECTOR))
                                },
                                MenuItem {
                                    action: Some(id::FOLLOW_CONNECTION.into()),
                                    ..item(id::FOLLOW_CONNECTION_ITEM, tr(t::FOLLOW_CONNECTION))
                                },
                                MenuItem {
                                    // (shown with a node among the devices)
                                    visible: false,
                                    action: Some(id::NODE_VIEW.into()),
                                    ..item(id::NODE_VIEW_ITEM, tr(t::NODE_VIEW))
                                },
                                MenuItem {
                                    // (enabled with a transceiver the core tunes)
                                    action: Some(id::RADIO_VIEW.into()),
                                    ..item(id::RADIO_VIEW_ITEM, tr(t::RADIO_VIEW))
                                },
                                MenuItem {
                                    // (shown with a modem that tells how it stands)
                                    visible: false,
                                    action: Some(id::MODEM_VIEW.into()),
                                    ..item(id::MODEM_VIEW_ITEM, tr(t::MODEM_VIEW))
                                },
                                MenuItem {
                                    // (shown with a soundmodem)
                                    visible: false,
                                    action: Some(id::WATERFALL.into()),
                                    ..item(id::WATERFALL_ITEM, tr(t::WATERFALL))
                                },
                                MenuItem {
                                    submenu: Some(vec![
                                        MenuItem {
                                            group: 1,
                                            action: Some(id::TOOLBAR_NO_TEXT.into()),
                                            ..item(id::TOOLBAR_NO_TEXT_ITEM, tr(t::TOOLBAR_NO_TEXT))
                                        },
                                        MenuItem {
                                            group: 1,
                                            action: Some(id::TOOLBAR_TEXT_RIGHT.into()),
                                            ..item(
                                                id::TOOLBAR_TEXT_RIGHT_ITEM,
                                                tr(t::TOOLBAR_TEXT_RIGHT),
                                            )
                                        },
                                        MenuItem {
                                            group: 1,
                                            action: Some(id::TOOLBAR_TEXT_BOTTOM.into()),
                                            ..item(
                                                id::TOOLBAR_TEXT_BOTTOM_ITEM,
                                                tr(t::TOOLBAR_TEXT_BOTTOM),
                                            )
                                        },
                                    ]),
                                    ..item(id::TOOLBAR_MENU, tr(t::TOOLBAR_MENU))
                                },
                            ]),
                            ..item(id::VIEW_MENU, tr(t::VIEW_MENU))
                        },
                        MenuItem {
                            submenu: Some(vec![
                                MenuItem {
                                    image_index: Some(5),
                                    action: Some(id::SETTINGS.into()),
                                    ..item(id::SETTINGS_ITEM, tr(t::SETTINGS_ITEM))
                                },
                                MenuItem {
                                    image_index: Some(21),
                                    action: Some(id::NODE_SETTINGS.into()),
                                    ..item(id::NODE_SETTINGS_ITEM, tr(t::NODE_SETTINGS))
                                },
                                MenuItem {
                                    image_index: Some(11),
                                    action: Some(id::STATIONS.into()),
                                    ..item(id::STATIONS_ITEM, tr(t::STATIONS))
                                },
                                MenuItem {
                                    action: Some(id::PING.into()),
                                    ..item(id::PING_ITEM, tr(t::PING))
                                },
                                MenuItem {
                                    image_index: Some(6),
                                    action: Some(id::LANGUAGE.into()),
                                    ..item(id::LANGUAGE_ITEM, tr(t::LANGUAGE))
                                },
                            ]),
                            ..item(id::TOOLS_MENU, tr(t::TOOLS_MENU))
                        },
                        MenuItem {
                            submenu: Some(vec![
                                MenuItem {
                                    action: Some(id::HANDBOOK.into()),
                                    ..item(id::HANDBOOK_ITEM, tr(t::HANDBOOK))
                                },
                                MenuItem {
                                    action: Some(id::WEBSITE.into()),
                                    ..item(id::WEBSITE_ITEM, tr(t::WEBSITE))
                                },
                                MenuItem {
                                    action: Some(id::CHECK_UPDATES.into()),
                                    ..item(id::CHECK_UPDATES_ITEM, tr(t::CHECK_UPDATES))
                                },
                                MenuItem {
                                    action: Some(id::INFO.into()),
                                    ..item(id::INFO_ITEM, tr(t::INFO))
                                },
                            ]),
                            ..item(id::INFO_MENU, tr(t::INFO_MENU))
                        },
                        // not in Paxon 3: a beacon that repeats, a new version, the core
                        // switcher and the radio ports at the right end, shown once there are a
                        // beacon, a version, a core and ports (`menu_marks.rs`); the switcher's
                        // list filled by the program (`core_switcher.rs`)
                        MenuItem {
                            visible: false,
                            right: true,
                            action: Some(id::BEACON.into()),
                            mark: Some(StatusMark { symbol: Symbol::Beacon, ..Default::default() }),
                            ..item(id::BEACON_MARK, String::new())
                        },
                        MenuItem {
                            visible: false,
                            right: true,
                            checked: true,
                            mark: Some(StatusMark { symbol: Symbol::Update, ..Default::default() }),
                            ..item(id::UPDATE_BUTTON, String::new())
                        },
                        MenuItem {
                            visible: false,
                            right: true,
                            mark: Some(StatusMark {
                                symbol: Symbol::Computer,
                                drop_down: true,
                                ..Default::default()
                            }),
                            submenu: Some(vec![
                                item(id::CORE_LOCAL_ITEM, String::new()),
                                separator(id::CORE_MENU_SEPARATOR),
                                MenuItem {
                                    visible: false,
                                    action: Some(id::CORE_UPDATE.into()),
                                    ..item(id::CORE_UPDATE_ITEM, tr(t::CORE_UPDATE))
                                },
                                MenuItem {
                                    action: Some(id::CORE_CONNECTION.into()),
                                    ..item(id::CORE_CONNECTION_ITEM, tr(t::CORE_CONNECTION))
                                },
                                MenuItem {
                                    action: Some(id::REMOTE_ACCESS.into()),
                                    ..item(id::REMOTE_ACCESS_ITEM, tr(t::REMOTE_ACCESS))
                                },
                                MenuItem {
                                    action: Some(id::CORE_FAVORITES.into()),
                                    ..item(id::CORE_FAVORITES_ITEM, tr(t::CORE_FAVORITES))
                                },
                            ]),
                            ..item(id::CORE_MENU, String::new())
                        },
                        MenuItem {
                            right: true,
                            action: Some(id::DEVICE_SETTINGS.into()),
                            hint: no_devices,
                            mark: Some(StatusMark {
                                symbol: Symbol::Antenna,
                                ..Default::default()
                            }),
                            ..item(id::PORTS_ITEM, String::new())
                        },
                    ],
                    // the hints of the ports and the core
                    show_hint: Some(true),
                    ..Default::default()
                },
                Toolbar {
                    name: id::TOOLBAR.into(),
                    caption: tr(t::TOOLBAR),
                    row: 1,
                    images: Some(id::TOOLBAR_IMAGES.into()),
                    process_shortcuts: true,
                    show_hint: Some(true),
                    items: vec![
                        MenuItem {
                            hint: tr(t::CONNECT_HINT),
                            image_index: Some(0),
                            image_and_text: true,
                            action: Some(id::CONNECT.into()),
                            ..item(id::CONNECT_BUTTON, tr(t::CONNECT))
                        },
                        MenuItem {
                            hint: tr(t::DISCONNECT_HINT),
                            image_index: Some(1),
                            image_and_text: true,
                            action: Some(id::DISCONNECT.into()),
                            ..item(id::DISCONNECT_BUTTON, tr(t::DISCONNECT))
                        },
                        separator(id::TOOLBAR_SEPARATOR_1),
                        MenuItem {
                            image_index: Some(2),
                            image_and_text: true,
                            action: Some(id::SEND.into()),
                            ..item(id::SEND_BUTTON, tr(t::SEND))
                        },
                        MenuItem {
                            image_index: Some(3),
                            image_and_text: true,
                            group: 1,
                            action: Some(id::SAVE.into()),
                            ..item(id::SAVE_BUTTON, tr(t::SAVE))
                        },
                        MenuItem {
                            image_index: Some(10),
                            image_and_text: true,
                            action: Some(id::STOP.into()),
                            ..item(id::STOP_BUTTON, tr(t::STOP))
                        },
                        separator(id::TOOLBAR_SEPARATOR_2),
                        MenuItem {
                            image_index: Some(5),
                            image_and_text: true,
                            action: Some(id::SETTINGS.into()),
                            ..item(id::SETTINGS_BUTTON, tr(t::SETTINGS))
                        },
                        MenuItem {
                            // (shown with a node among the devices, as the item of its window)
                            visible: false,
                            image_index: Some(21),
                            image_and_text: true,
                            action: Some(id::NODE_SETTINGS.into()),
                            ..item(id::NODE_SETTINGS_BUTTON, tr(i18n::form::node_device::TITLE))
                        },
                        MenuItem {
                            image_index: Some(11),
                            image_and_text: true,
                            action: Some(id::STATIONS.into()),
                            ..item(id::STATIONS_BUTTON, tr(t::STATIONS))
                        },
                    ],
                    ..Default::default()
                },
            ]),
        )
        .at(0, 0, 581, 50),
        ctl(
            id::STATUS_BAR,
            Kind::StatusBar(vec![
                Pane { size: 102, ..Default::default() },
                Pane {
                    // 42 px less than in Delphi: 16 given to the link fields F and M (Segoe
                    // UI), 60 to the station type and 36 to the other station's call, 70 taken
                    // over from the effective baud rate (now in the link inspector); a wider
                    // window gives them back
                    size: 93,
                    stretch: 1,
                    max_size: 270,
                    truncation: Truncation::Path,
                    ..Default::default()
                },
                // own call, the other station and its type before the link fields (not
                // in Delphi, where the own call came last)
                Pane {
                    size: 67,
                    caption: tr(t::STATUS_BAR_PANE_9),
                    hint: tr(t::STATUS_BAR_PANE_9_HINT),
                    centered: true,
                    ..Default::default()
                },
                // the other station (not in Delphi; the monitor: its destination)
                Pane {
                    size: 67,
                    hint: tr(t::STATUS_BAR_CALL_HINT),
                    centered: true,
                    truncation: Truncation::End,
                    ..Default::default()
                },
                // the station type of the connection (not in Delphi)
                Pane {
                    size: 60,
                    hint: tr(t::STATUS_BAR_STATION_TYPE_HINT),
                    centered: true,
                    truncation: Truncation::End,
                    ..Default::default()
                },
                Pane {
                    size: 27,
                    caption: tr(t::STATUS_BAR_PANE_4),
                    hint: tr(t::STATUS_BAR_PANE_4_HINT),
                    centered: true,
                    ..Default::default()
                },
                Pane {
                    size: 27,
                    caption: tr(t::STATUS_BAR_PANE_5),
                    hint: tr(t::STATUS_BAR_PANE_5_HINT),
                    centered: true,
                    ..Default::default()
                },
                Pane {
                    size: 36,
                    caption: tr(t::STATUS_BAR_PANE_6),
                    hint: tr(t::STATUS_BAR_PANE_6_HINT),
                    centered: true,
                    ..Default::default()
                },
                Pane {
                    size: 35,
                    caption: tr(t::STATUS_BAR_PANE_7),
                    hint: tr(t::STATUS_BAR_PANE_7_HINT),
                    centered: true,
                    ..Default::default()
                },
                Pane {
                    size: 67,
                    caption: tr(t::STATUS_BAR_PANE_8),
                    hint: tr(t::STATUS_BAR_PANE_8_HINT),
                    centered: true,
                    truncation: Truncation::End,
                    ..Default::default()
                },
            ]),
        )
        .at(0, 280, 581, 20)
        .with(|c| c.show_hint = Some(true))
        .children([
            ctl(
                id::PROGRESS,
                Kind::Gauge(Gauge {
                    min: 0,
                    max: 100,
                    progress: 100,
                    fore: Rgb::new(255, 216, 0),
                    back: color::BTN_FACE,
                    border: false,
                    show_text: false,
                }),
            )
            .at(2, 4, 96, 13),
            label(id::PROGRESS_TEXT, "0%".into())
                .text_align(HAlign::Center, VAlign::Center)
                .no_accel()
                .transparent()
                .at(2, 4, 96, 12)
                .hidden(),
        ]),
    ])
    .finish(fonts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The link fields of the status bar take their widest values in the dialog font (Segoe UI
    /// where the system has it, Selawik everywhere): tries, unacknowledged frames, T1 ("dama"),
    /// max frame (up to 127 with extended sequence numbers), the own call and the other
    /// station's with their SSID, and the station type.
    #[test]
    fn the_status_fields_take_their_widest_values() {
        let widest: [(usize, &[&str]); 7] = [
            (5, &["T99"]),
            (6, &["U99", "127"]),
            (7, &["dama", "F99"]),
            (8, &["M127"]),
            (2, &["DB0XYZ-15", "MYCALL"]),
            (3, &["DB0XYZ-15"]),
            (4, &["Mailbox", "Terminal", "Terminale", "Convers", "Cluster"]),
        ];
        let mut sets = vec![crate::resources::fonts().with_selawik()];
        if crate::resources::fonts().has_segoe() {
            sets.push(crate::resources::fonts());
        }
        let mut wrong = Vec::new();
        for fonts in sets {
            let root = build(Language::German, &fonts);
            let Kind::StatusBar(panes) = &root.find(id::STATUS_BAR).unwrap().kind else {
                panic!("no status bar")
            };
            let face = fonts.dialog(false);
            for (i, texts) in widest {
                for text in texts {
                    let w = widgets::theme::caption_width(text, &face);
                    // the room inside the frame (see `toolbar::paint_statusbar`)
                    if w > panes[i].size - 6 {
                        wrong.push(format!("{text:?}: {w} px, pane {i} {}", panes[i].size));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// A wider window gives the file name pane up to 270 px (Delphi `MaxSize`).
    #[test]
    fn status_bar_stretches_the_file_name_pane() {
        let fonts = crate::resources::fonts();
        let mut root = build(Language::German, &fonts);
        let name_w = |root: &Control| {
            let bar = root.find(id::STATUS_BAR).unwrap();
            let Kind::StatusBar(panes) = &bar.kind else { panic!("no status bar") };
            widgets::widget::pane_bounds(panes, bar.rect.w)[1].unwrap().1
        };
        let w = name_w(&root);
        root.rect.w += 100;
        root.layout(&fonts);
        assert_eq!(name_w(&root), w + 100);
        root.rect.w += 300;
        root.layout(&fonts);
        assert_eq!(name_w(&root), 270);
    }
}
