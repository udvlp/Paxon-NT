//! The main window: menus, toolbars, consoles, input and status bar.

use i18n::Language;
use i18n::form::main as t;
use widgets::form::Align;
use widgets::input::Mods;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, Rgb, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "main";
    pub const BOX_READ: &str = "box_read";
    pub const BOX_ERASE: &str = "box_erase";
    pub const BOX_UNCHECK: &str = "box_uncheck";
    pub const BOX_RUN: &str = "box_run";
    pub const CONNECT: &str = "connect";
    pub const DISCONNECT: &str = "disconnect";
    pub const DEVICE_STATUS: &str = "device_status";
    pub const CLEAR_CONSOLE: &str = "clear_console";
    pub const SHOW_DOS_UMLAUTS: &str = "show_dos_umlauts";
    pub const SEND_DOS_UMLAUTS: &str = "send_dos_umlauts";
    pub const COPY: &str = "copy";
    pub const CUT: &str = "cut";
    pub const DELETE: &str = "delete";
    pub const PASTE: &str = "paste";
    pub const SELECT_ALL: &str = "select_all";
    pub const EXIT: &str = "exit";
    pub const HELP: &str = "help";
    pub const INFO: &str = "info";
    pub const HINT: &str = "hint";
    pub const LANGUAGE: &str = "language";
    pub const LOCAL_ECHO: &str = "local_echo";
    pub const MACROS: &str = "macros";
    pub const CHANGEOVER: &str = "changeover";
    pub const BREAKIN: &str = "breakin";
    pub const SEND: &str = "send";
    pub const SAVE: &str = "save";
    pub const SETTINGS: &str = "settings";
    pub const STATIONS: &str = "stations";
    pub const REPAIR_DATABASE: &str = "repair_database";
    pub const ADD_STATIONS: &str = "add_stations";
    pub const STOP: &str = "stop";
    pub const TOOLBAR_NO_TEXT: &str = "toolbar_no_text";
    pub const TOOLBAR_TEXT_RIGHT: &str = "toolbar_text_right";
    pub const TOOLBAR_TEXT_BOTTOM: &str = "toolbar_text_bottom";
    pub const PRINT: &str = "print";
    pub const CLIENT: &str = "client";
    pub const OUTPUT: &str = "output";
    pub const INPUT: &str = "input";
    pub const GUTTER: &str = "gutter";
    pub const GUTTER_LINE: &str = "gutter_line";
    pub const MONITOR: &str = "monitor";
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
    pub const PRINT_ITEM: &str = "print_item";
    pub const FILE_SEPARATOR_2: &str = "file_separator_2";
    pub const EXIT_ITEM: &str = "exit_item";
    pub const CONNECTION_MENU: &str = "connection_menu";
    pub const CONNECT_ITEM: &str = "connect_item";
    pub const DISCONNECT_ITEM: &str = "disconnect_item";
    pub const CONNECTION_SEPARATOR_1: &str = "connection_separator_1";
    pub const LOCAL_ECHO_ITEM: &str = "local_echo_item";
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
    pub const VIEW_MENU: &str = "view_menu";
    pub const DEVICE_STATUS_ITEM: &str = "device_status_item";
    pub const TOOLBAR_MENU: &str = "toolbar_menu";
    pub const TOOLBAR_NO_TEXT_ITEM: &str = "toolbar_no_text_item";
    pub const TOOLBAR_TEXT_RIGHT_ITEM: &str = "toolbar_text_right_item";
    pub const TOOLBAR_TEXT_BOTTOM_ITEM: &str = "toolbar_text_bottom_item";
    pub const TOOLS_MENU: &str = "tools_menu";
    pub const SETTINGS_ITEM: &str = "settings_item";
    pub const LANGUAGE_ITEM: &str = "language_item";
    pub const STATIONS_MENU: &str = "stations_menu";
    pub const STATIONS_ITEM: &str = "stations_item";
    pub const REPAIR_DATABASE_ITEM: &str = "repair_database_item";
    pub const HELP_MENU: &str = "help_menu";
    pub const HELP_ITEM: &str = "help_item";
    pub const HELP_SEPARATOR: &str = "help_separator";
    pub const INFO_ITEM: &str = "info_item";
    pub const TOOLBAR: &str = "toolbar";
    pub const CONNECT_BUTTON: &str = "connect_button";
    pub const DISCONNECT_BUTTON: &str = "disconnect_button";
    pub const TOOLBAR_SEPARATOR_1: &str = "toolbar_separator_1";
    pub const SEND_BUTTON: &str = "send_button";
    pub const SAVE_BUTTON: &str = "save_button";
    pub const STOP_BUTTON: &str = "stop_button";
    pub const TOOLBAR_SEPARATOR_2: &str = "toolbar_separator_2";
    pub const SETTINGS_BUTTON: &str = "settings_button";
    pub const STATIONS_BUTTON: &str = "stations_button";
    pub const STATUS_BAR: &str = "status_bar";
    pub const PROGRESS: &str = "progress";
    pub const PROGRESS_TEXT: &str = "progress_text";
    pub const DEVICE_IMAGE: &str = "device_image";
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
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: "...".into(),
            placement: Placement::CenterOnScreen,
            key_preview: true,
            active_control: Some(id::INPUT.into()),
            border_width: 3,
            actions: vec![
                Action {
                    name: id::BOX_READ.into(),
                    caption: tr(t::BOX_READ),
                    image_index: Some(18),
                    ..Default::default()
                },
                Action {
                    name: id::BOX_ERASE.into(),
                    caption: tr(t::BOX_ERASE),
                    image_index: Some(19),
                    ..Default::default()
                },
                Action {
                    name: id::BOX_UNCHECK.into(),
                    caption: tr(t::BOX_UNCHECK),
                    image_index: Some(17),
                    ..Default::default()
                },
                Action {
                    name: id::BOX_RUN.into(),
                    caption: tr(t::BOX_RUN),
                    image_index: Some(20),
                    ..Default::default()
                },
                Action {
                    name: id::CONNECT.into(),
                    caption: tr(t::CONNECT),
                    hint: tr(t::CONNECT_HINT),
                    image_index: Some(0),
                    ..Default::default()
                },
                Action {
                    name: id::DISCONNECT.into(),
                    caption: tr(t::DISCONNECT),
                    hint: tr(t::DISCONNECT_HINT),
                    image_index: Some(1),
                    ..Default::default()
                },
                Action {
                    name: id::DEVICE_STATUS.into(),
                    caption: tr(t::DEVICE_STATUS),
                    ..Default::default()
                },
                Action {
                    name: id::CLEAR_CONSOLE.into(),
                    caption: tr(t::CLEAR_CONSOLE),
                    ..Default::default()
                },
                Action {
                    name: id::SHOW_DOS_UMLAUTS.into(),
                    caption: tr(t::SHOW_DOS_UMLAUTS),
                    ..Default::default()
                },
                Action {
                    name: id::SEND_DOS_UMLAUTS.into(),
                    caption: tr(t::SEND_DOS_UMLAUTS),
                    ..Default::default()
                },
                Action {
                    name: id::COPY.into(),
                    caption: tr(t::COPY),
                    shortcut: Some(Shortcut {
                        key: 67,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    image_index: Some(14),
                    ..Default::default()
                },
                Action {
                    name: id::CUT.into(),
                    caption: tr(t::CUT),
                    shortcut: Some(Shortcut {
                        key: 88,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    image_index: Some(13),
                    ..Default::default()
                },
                Action {
                    name: id::DELETE.into(),
                    caption: tr(t::DELETE),
                    shortcut: Some(Shortcut {
                        key: 46,
                        mods: Mods { shift: false, ctrl: false, alt: false },
                    }),
                    image_index: Some(16),
                    ..Default::default()
                },
                Action {
                    name: id::PASTE.into(),
                    caption: tr(t::PASTE),
                    shortcut: Some(Shortcut {
                        key: 86,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    image_index: Some(15),
                    ..Default::default()
                },
                Action {
                    name: id::SELECT_ALL.into(),
                    caption: tr(t::SELECT_ALL),
                    enabled: false,
                    shortcut: Some(Shortcut {
                        key: 65,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    ..Default::default()
                },
                Action { name: id::EXIT.into(), caption: tr(t::EXIT), ..Default::default() },
                Action { name: id::HELP.into(), caption: tr(t::HELP), ..Default::default() },
                Action { name: id::INFO.into(), caption: tr(t::INFO), ..Default::default() },
                Action {
                    name: id::HINT.into(),
                    shortcut: Some(Shortcut {
                        key: 72,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    ..Default::default()
                },
                Action {
                    name: id::LANGUAGE.into(),
                    caption: tr(t::LANGUAGE),
                    image_index: Some(6),
                    ..Default::default()
                },
                Action {
                    name: id::LOCAL_ECHO.into(),
                    caption: tr(t::LOCAL_ECHO),
                    enabled: false,
                    shortcut: Some(Shortcut {
                        key: 69,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    ..Default::default()
                },
                Action { name: id::MACROS.into(), caption: tr(t::MACROS), ..Default::default() },
                Action {
                    name: id::CHANGEOVER.into(),
                    caption: tr(t::CHANGEOVER),
                    enabled: false,
                    shortcut: Some(Shortcut {
                        key: 89,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    ..Default::default()
                },
                Action {
                    name: id::BREAKIN.into(),
                    caption: tr(t::BREAKIN),
                    enabled: false,
                    shortcut: Some(Shortcut {
                        key: 66,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    ..Default::default()
                },
                Action {
                    name: id::SEND.into(),
                    caption: tr(t::SEND),
                    image_index: Some(2),
                    ..Default::default()
                },
                Action {
                    name: id::SAVE.into(),
                    caption: tr(t::SAVE),
                    image_index: Some(3),
                    ..Default::default()
                },
                Action {
                    name: id::SETTINGS.into(),
                    caption: tr(t::SETTINGS),
                    image_index: Some(5),
                    ..Default::default()
                },
                Action {
                    name: id::STATIONS.into(),
                    caption: tr(t::STATIONS),
                    image_index: Some(11),
                    ..Default::default()
                },
                Action {
                    name: id::REPAIR_DATABASE.into(),
                    caption: tr(t::REPAIR_DATABASE),
                    ..Default::default()
                },
                Action {
                    name: id::ADD_STATIONS.into(),
                    caption: tr(t::ADD_STATIONS),
                    ..Default::default()
                },
                Action {
                    name: id::STOP.into(),
                    caption: tr(t::STOP),
                    image_index: Some(10),
                    ..Default::default()
                },
                Action {
                    name: id::TOOLBAR_NO_TEXT.into(),
                    caption: tr(t::TOOLBAR_NO_TEXT),
                    auto_check: true,
                    group: 22,
                    ..Default::default()
                },
                Action {
                    name: id::TOOLBAR_TEXT_RIGHT.into(),
                    caption: tr(t::TOOLBAR_TEXT_RIGHT),
                    auto_check: true,
                    group: 22,
                    ..Default::default()
                },
                Action {
                    name: id::TOOLBAR_TEXT_BOTTOM.into(),
                    caption: tr(t::TOOLBAR_TEXT_BOTTOM),
                    auto_check: true,
                    group: 22,
                    ..Default::default()
                },
                Action {
                    name: id::PRINT.into(),
                    caption: tr(t::PRINT),
                    shortcut: Some(Shortcut {
                        key: 80,
                        mods: Mods { shift: false, ctrl: true, alt: false },
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        Rect::new(0, 0, 581, 300),
    );
    form.child(
        id::CLIENT,
        Kind::Panel(Panel {
            outer_edge: Edge::None,
            no_paint: true,
            resize_events: true,
            ..Default::default()
        }),
        Rect::new(9, 50, 563, 221),
        |c| {
            c.align = Align::Fill;
            c.tab_order = Some(0);
            c.child(
                id::OUTPUT,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    no_paint: true,
                    ..Default::default()
                }),
                Rect::new(0, 0, 563, 128),
                |c| {
                    c.align = Align::Fill;
                    c.color = color::WINDOW;
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::INPUT,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    no_paint: true,
                    ..Default::default()
                }),
                Rect::new(0, 132, 563, 32),
                |c| {
                    c.align = Align::Bottom;
                    c.color = color::WINDOW;
                    c.tab_order = Some(0);
                    c.child(
                        id::GUTTER,
                        Kind::Panel(Panel {
                            outer_edge: Edge::None,
                            inherit_background: false,
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 15, 28),
                        |c| {
                            c.align = Align::Left;
                            c.color = color::DK_SHADOW;
                            c.tab_order = Some(0);
                            c.cursor = Some(Cursor::Arrow);
                            c.child(
                                id::GUTTER_LINE,
                                Kind::Shape(Shape {
                                    fill: Some(color::WINDOW),
                                    pen: Rgb::new(128, 128, 128),
                                    pen_width: 1,
                                }),
                                Rect::new(14, 0, 1, 28),
                                |c| {
                                    c.align = Align::Right;
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                id::MONITOR,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    single_border: true,
                    ..Default::default()
                }),
                Rect::new(0, 189, 563, 32),
                |c| {
                    c.align = Align::Bottom;
                    c.color = color::WINDOW;
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::CHANNEL_SPLITTER,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    inherit_background: false,
                    no_paint: true,
                    resize_events: true,
                    fit_dock: true,
                    ..Default::default()
                }),
                Rect::new(0, 164, 563, 25),
                |c| {
                    c.align = Align::Bottom;
                    c.tab_order = Some(4);
                    c.cursor = Some(Cursor::SizeNS);
                    c.child(
                        id::CHANNEL_SPLITTER_CORNER,
                        Kind::Panel(Panel {
                            outer_edge: Edge::None,
                            inherit_background: false,
                            ..Default::default()
                        }),
                        Rect::new(548, 0, 15, 25),
                        |c| {
                            c.align = Align::Right;
                            c.tab_order = Some(0);
                            c.mouse_events = true;
                            c.cursor = Some(Cursor::SizeNS);
                        },
                    );
                    c.child(
                        id::CHANNEL_SPLITTER_BAR,
                        Kind::Panel(Panel {
                            outer_edge: Edge::None,
                            inherit_background: false,
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 548, 25),
                        |c| {
                            c.align = Align::Fill;
                            c.tab_order = Some(1);
                            c.mouse_events = true;
                            c.cursor = Some(Cursor::SizeNS);
                            c.child(
                                id::CHANNEL_DOCK,
                                Kind::Dock(vec![Toolbar {
                                    name: id::CHANNEL_BAR.into(),
                                    caption: tr(t::CHANNEL_BAR),
                                    images: Some(id::CHANNEL_IMAGES.into()),
                                    shrink: Shrink::Wrap,
                                    show_hint: Some(true),
                                    ..Default::default()
                                }]),
                                Rect::new(0, 0, 548, 26),
                                |c| {
                                    c.mouse_events = true;
                                    c.cursor = Some(Cursor::SizeNS);
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                id::INPUT_SPLITTER,
                Kind::Panel(Panel {
                    outer_edge: Edge::None,
                    inherit_background: false,
                    no_paint: true,
                    resize_events: true,
                    ..Default::default()
                }),
                Rect::new(0, 128, 563, 4),
                |c| {
                    c.align = Align::Bottom;
                    c.tab_order = Some(3);
                    c.cursor = Some(Cursor::SizeNS);
                    c.child(
                        id::INPUT_SPLITTER_BAR,
                        Kind::Panel(Panel {
                            outer_edge: Edge::None,
                            inherit_background: false,
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 548, 4),
                        |c| {
                            c.align = Align::Fill;
                            c.tab_order = Some(0);
                            c.mouse_events = true;
                            c.cursor = Some(Cursor::SizeNS);
                        },
                    );
                    c.child(
                        id::INPUT_SPLITTER_CORNER,
                        Kind::Panel(Panel {
                            outer_edge: Edge::None,
                            inherit_background: false,
                            ..Default::default()
                        }),
                        Rect::new(548, 0, 15, 4),
                        |c| {
                            c.align = Align::Right;
                            c.tab_order = Some(1);
                            c.mouse_events = true;
                            c.cursor = Some(Cursor::SizeNS);
                        },
                    );
                },
            );
        },
    );
    form.child(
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
                        name: id::FILE_MENU.into(),
                        caption: tr(t::FILE_MENU),
                        submenu: Some(vec![
                            MenuItem {
                                name: id::SEND_ITEM.into(),
                                caption: tr(t::SEND),
                                image_index: Some(2),
                                action: Some(id::SEND.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::SAVE_ITEM.into(),
                                caption: tr(t::SAVE),
                                image_index: Some(3),
                                action: Some(id::SAVE.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::STOP_ITEM.into(),
                                caption: tr(t::STOP),
                                image_index: Some(10),
                                action: Some(id::STOP.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::FILE_SEPARATOR_1.into(),
                                separator: true,
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::PRINT_ITEM.into(),
                                caption: tr(t::PRINT),
                                shortcut: Some(Shortcut {
                                    key: 80,
                                    mods: Mods { shift: false, ctrl: true, alt: false },
                                }),
                                action: Some(id::PRINT.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::FILE_SEPARATOR_2.into(),
                                separator: true,
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::EXIT_ITEM.into(),
                                caption: tr(t::EXIT),
                                action: Some(id::EXIT.into()),
                                ..Default::default()
                            },
                        ]),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::CONNECTION_MENU.into(),
                        caption: tr(t::CONNECTION_MENU),
                        submenu: Some(vec![
                            MenuItem {
                                name: id::CONNECT_ITEM.into(),
                                caption: tr(t::CONNECT_ITEM),
                                hint: tr(t::CONNECT_HINT),
                                image_index: Some(0),
                                action: Some(id::CONNECT.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::DISCONNECT_ITEM.into(),
                                caption: tr(t::DISCONNECT),
                                hint: tr(t::DISCONNECT_HINT),
                                image_index: Some(1),
                                action: Some(id::DISCONNECT.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::CONNECTION_SEPARATOR_1.into(),
                                separator: true,
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::LOCAL_ECHO_ITEM.into(),
                                caption: tr(t::LOCAL_ECHO),
                                enabled: false,
                                shortcut: Some(Shortcut {
                                    key: 69,
                                    mods: Mods { shift: false, ctrl: true, alt: false },
                                }),
                                action: Some(id::LOCAL_ECHO.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::CONNECTION_SEPARATOR_2.into(),
                                separator: true,
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::PACTOR_MENU.into(),
                                caption: tr(t::PACTOR_MENU),
                                submenu: Some(vec![
                                    MenuItem {
                                        name: id::CHANGEOVER_ITEM.into(),
                                        caption: tr(t::CHANGEOVER),
                                        enabled: false,
                                        shortcut: Some(Shortcut {
                                            key: 89,
                                            mods: Mods { shift: false, ctrl: true, alt: false },
                                        }),
                                        action: Some(id::CHANGEOVER.into()),
                                        ..Default::default()
                                    },
                                    MenuItem {
                                        name: id::BREAKIN_ITEM.into(),
                                        caption: tr(t::BREAKIN),
                                        enabled: false,
                                        shortcut: Some(Shortcut {
                                            key: 66,
                                            mods: Mods { shift: false, ctrl: true, alt: false },
                                        }),
                                        action: Some(id::BREAKIN.into()),
                                        ..Default::default()
                                    },
                                ]),
                                ..Default::default()
                            },
                        ]),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::EDIT_MENU.into(),
                        caption: tr(t::EDIT_MENU),
                        submenu: Some(vec![
                            MenuItem {
                                name: id::CUT_ITEM.into(),
                                caption: tr(t::CUT),
                                shortcut: Some(Shortcut {
                                    key: 88,
                                    mods: Mods { shift: false, ctrl: true, alt: false },
                                }),
                                image_index: Some(13),
                                action: Some(id::CUT.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::COPY_ITEM.into(),
                                caption: tr(t::COPY),
                                shortcut: Some(Shortcut {
                                    key: 67,
                                    mods: Mods { shift: false, ctrl: true, alt: false },
                                }),
                                image_index: Some(14),
                                action: Some(id::COPY.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::PASTE_ITEM.into(),
                                caption: tr(t::PASTE),
                                shortcut: Some(Shortcut {
                                    key: 86,
                                    mods: Mods { shift: false, ctrl: true, alt: false },
                                }),
                                image_index: Some(15),
                                action: Some(id::PASTE.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::DELETE_ITEM.into(),
                                caption: tr(t::DELETE),
                                shortcut: Some(Shortcut {
                                    key: 46,
                                    mods: Mods { shift: false, ctrl: false, alt: false },
                                }),
                                image_index: Some(16),
                                action: Some(id::DELETE.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::EDIT_SEPARATOR.into(),
                                separator: true,
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::CLEAR_CONSOLE_ITEM.into(),
                                caption: tr(t::CLEAR_CONSOLE),
                                action: Some(id::CLEAR_CONSOLE.into()),
                                ..Default::default()
                            },
                        ]),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::VIEW_MENU.into(),
                        caption: tr(t::VIEW_MENU),
                        submenu: Some(vec![
                            MenuItem {
                                name: id::DEVICE_STATUS_ITEM.into(),
                                caption: tr(t::DEVICE_STATUS),
                                action: Some(id::DEVICE_STATUS.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::TOOLBAR_MENU.into(),
                                caption: tr(t::TOOLBAR_MENU),
                                submenu: Some(vec![
                                    MenuItem {
                                        name: id::TOOLBAR_NO_TEXT_ITEM.into(),
                                        caption: tr(t::TOOLBAR_NO_TEXT),
                                        group: 1,
                                        action: Some(id::TOOLBAR_NO_TEXT.into()),
                                        ..Default::default()
                                    },
                                    MenuItem {
                                        name: id::TOOLBAR_TEXT_RIGHT_ITEM.into(),
                                        caption: tr(t::TOOLBAR_TEXT_RIGHT),
                                        group: 1,
                                        action: Some(id::TOOLBAR_TEXT_RIGHT.into()),
                                        ..Default::default()
                                    },
                                    MenuItem {
                                        name: id::TOOLBAR_TEXT_BOTTOM_ITEM.into(),
                                        caption: tr(t::TOOLBAR_TEXT_BOTTOM),
                                        group: 1,
                                        action: Some(id::TOOLBAR_TEXT_BOTTOM.into()),
                                        ..Default::default()
                                    },
                                ]),
                                ..Default::default()
                            },
                        ]),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::TOOLS_MENU.into(),
                        caption: tr(t::TOOLS_MENU),
                        submenu: Some(vec![
                            MenuItem {
                                name: id::SETTINGS_ITEM.into(),
                                caption: tr(t::SETTINGS_ITEM),
                                image_index: Some(5),
                                action: Some(id::SETTINGS.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::LANGUAGE_ITEM.into(),
                                caption: tr(t::LANGUAGE),
                                image_index: Some(6),
                                action: Some(id::LANGUAGE.into()),
                                ..Default::default()
                            },
                        ]),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::STATIONS_MENU.into(),
                        caption: tr(t::STATIONS_MENU),
                        submenu: Some(vec![
                            MenuItem {
                                name: id::STATIONS_ITEM.into(),
                                caption: tr(t::STATIONS),
                                image_index: Some(11),
                                action: Some(id::STATIONS.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::REPAIR_DATABASE_ITEM.into(),
                                caption: tr(t::REPAIR_DATABASE),
                                action: Some(id::REPAIR_DATABASE.into()),
                                ..Default::default()
                            },
                        ]),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::HELP_MENU.into(),
                        caption: tr(t::HELP_MENU),
                        submenu: Some(vec![
                            MenuItem {
                                name: id::HELP_ITEM.into(),
                                caption: tr(t::HELP),
                                action: Some(id::HELP.into()),
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::HELP_SEPARATOR.into(),
                                separator: true,
                                ..Default::default()
                            },
                            MenuItem {
                                name: id::INFO_ITEM.into(),
                                caption: tr(t::INFO),
                                action: Some(id::INFO.into()),
                                ..Default::default()
                            },
                        ]),
                        ..Default::default()
                    },
                ],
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
                        name: id::CONNECT_BUTTON.into(),
                        caption: tr(t::CONNECT),
                        hint: tr(t::CONNECT_HINT),
                        image_index: Some(0),
                        image_and_text: true,
                        action: Some(id::CONNECT.into()),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::DISCONNECT_BUTTON.into(),
                        caption: tr(t::DISCONNECT),
                        hint: tr(t::DISCONNECT_HINT),
                        image_index: Some(1),
                        image_and_text: true,
                        action: Some(id::DISCONNECT.into()),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::TOOLBAR_SEPARATOR_1.into(),
                        separator: true,
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::SEND_BUTTON.into(),
                        caption: tr(t::SEND),
                        image_index: Some(2),
                        image_and_text: true,
                        action: Some(id::SEND.into()),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::SAVE_BUTTON.into(),
                        caption: tr(t::SAVE),
                        image_index: Some(3),
                        image_and_text: true,
                        group: 1,
                        action: Some(id::SAVE.into()),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::STOP_BUTTON.into(),
                        caption: tr(t::STOP),
                        image_index: Some(10),
                        image_and_text: true,
                        action: Some(id::STOP.into()),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::TOOLBAR_SEPARATOR_2.into(),
                        separator: true,
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::SETTINGS_BUTTON.into(),
                        caption: tr(t::SETTINGS),
                        image_index: Some(5),
                        image_and_text: true,
                        action: Some(id::SETTINGS.into()),
                        ..Default::default()
                    },
                    MenuItem {
                        name: id::STATIONS_BUTTON.into(),
                        caption: tr(t::STATIONS),
                        image_index: Some(11),
                        image_and_text: true,
                        action: Some(id::STATIONS.into()),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        ]),
        Rect::new(0, 0, 581, 50),
        |_| {},
    );
    form.child(
        id::STATUS_BAR,
        Kind::StatusBar(vec![
            Pane { size: 102, ..Default::default() },
            Pane { size: 135, ..Default::default() },
            Pane {
                size: 70,
                hint: tr(t::STATUS_BAR_PANE_3_HINT),
                centered: true,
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
                size: 33,
                caption: tr(t::STATUS_BAR_PANE_6),
                hint: tr(t::STATUS_BAR_PANE_6_HINT),
                centered: true,
                ..Default::default()
            },
            Pane {
                size: 22,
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
                ..Default::default()
            },
            Pane {
                size: 67,
                caption: tr(t::STATUS_BAR_PANE_9),
                hint: tr(t::STATUS_BAR_PANE_9_HINT),
                centered: true,
                ..Default::default()
            },
            Pane { size: 19, framed: false, ..Default::default() },
            Pane { size: 67, framed: false, ..Default::default() },
        ]),
        Rect::new(0, 280, 581, 20),
        |c| {
            c.show_hint = Some(true);
            c.child(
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
                Rect::new(2, 4, 96, 13),
                |_| {},
            );
            c.child(
                id::PROGRESS_TEXT,
                Kind::Label(Label {
                    caption: "0%".into(),
                    align: HAlign::Center,
                    valign: VAlign::Center,
                    transparent: true,
                    accel: false,
                    ..Default::default()
                }),
                Rect::new(2, 4, 96, 12),
                |c| {
                    c.visible = false;
                },
            );
            c.child(
                id::DEVICE_IMAGE,
                Kind::Image(Image { center: true, clickable: true, ..Default::default() }),
                Rect::new(550, 2, 19, 18),
                |_| {},
            );
        },
    );
    form.layout(fonts);
    form
}
