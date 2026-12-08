//! The wizard that sends files and texts.

use i18n::Language;
use i18n::form::send_file as t;
use widgets::form::{Align, Anchors};
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, Rgb, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "send_file";
    pub const PAGES: &str = "pages";
    pub const START_PAGE: &str = "start_page";
    pub const PROTOCOL_GROUP: &str = "protocol_group";
    pub const PROTOCOL_INFO: &str = "protocol_info";
    pub const PROTOCOL_LINE: &str = "protocol_line";
    pub const PROTOCOL_HEADING: &str = "protocol_heading";
    pub const PROTOCOL_AUTOBIN: &str = "protocol_autobin";
    pub const PROTOCOL_BINARY: &str = "protocol_binary";
    pub const PROTOCOL_TEXT: &str = "protocol_text";
    pub const PROTOCOL_DIDADIT: &str = "protocol_didadit";
    pub const SEND_GROUP: &str = "send_group";
    pub const SEND_FILES: &str = "send_files";
    pub const SEND_TEXT: &str = "send_text";
    pub const QUEUE_GROUP: &str = "queue_group";
    pub const QUEUE_PAGES: &str = "queue_pages";
    pub const QUEUE_DELETE: &str = "queue_delete";
    pub const QUEUE: &str = "queue";
    pub const QUEUE_EMPTY: &str = "queue_empty";
    pub const NOT_CONNECTED: &str = "not_connected";
    pub const FILES_PAGE: &str = "files_page";
    pub const FILES_GROUP: &str = "files_group";
    pub const FILES: &str = "files";
    pub const ADD_FILE: &str = "add_file";
    pub const REMOVE_FILE: &str = "remove_file";
    pub const TEXT_PAGE: &str = "text_page";
    pub const TEXT_GROUP: &str = "text_group";
    pub const TEXT: &str = "text";
    pub const TEXT_WORD_WRAP: &str = "text_word_wrap";
    pub const OPTIONS_PAGE: &str = "options_page";
    pub const OPTION_PAGES: &str = "option_pages";
    pub const BINARY_OPTIONS_PAGE: &str = "binary_options_page";
    pub const PARTS_GROUP: &str = "parts_group";
    pub const PART_SIZE_UNIT: &str = "part_size_unit";
    pub const PART_SIZE_LABEL: &str = "part_size_label";
    pub const SPLIT: &str = "split";
    pub const PART_SIZE_UPDOWN: &str = "part_size_updown";
    pub const PART_SIZE: &str = "part_size";
    pub const PARTS: &str = "parts";
    pub const PARTS_PROPERTIES: &str = "parts_properties";
    pub const TEXT_OPTIONS_PAGE: &str = "text_options_page";
    pub const WORD_WRAP_GROUP: &str = "word_wrap_group";
    pub const WORD_WRAP_UNIT: &str = "word_wrap_unit";
    pub const WORD_WRAP: &str = "word_wrap";
    pub const WORD_WRAP_UPDOWN: &str = "word_wrap_updown";
    pub const WORD_WRAP_WIDTH: &str = "word_wrap_width";
    pub const MAILBOX_GROUP: &str = "mailbox_group";
    pub const SEND_TEXT_BEFORE: &str = "send_text_before";
    pub const SEND_TEXT_AFTER: &str = "send_text_after";
    pub const TEXT_BEFORE: &str = "text_before";
    pub const TEXT_AFTER: &str = "text_after";
    pub const TEMPLATES_BEFORE: &str = "templates_before";
    pub const TEMPLATES_AFTER: &str = "templates_after";
    pub const PGP_PAGE: &str = "pgp_page";
    pub const PGP_GROUP: &str = "pgp_group";
    pub const PGP_KEY_LABEL: &str = "pgp_key_label";
    pub const PGP_PASSPHRASE_NOTE: &str = "pgp_passphrase_note";
    pub const PGP_SIGN: &str = "pgp_sign";
    pub const PGP_KEY: &str = "pgp_key";
    pub const PGP_INFO_GROUP: &str = "pgp_info_group";
    pub const PGP_INFO: &str = "pgp_info";
    pub const PGP_OPTIONS_GROUP: &str = "pgp_options_group";
    pub const PGP_COMMENT_LABEL: &str = "pgp_comment_label";
    pub const PGP_COMMENT: &str = "pgp_comment";
    pub const BUTTON_PANEL: &str = "button_panel";
    pub const BUTTON_LINE: &str = "button_line";
    pub const DONE: &str = "done";
    pub const NEXT: &str = "next";
    pub const BACK: &str = "back";
    pub const CANCEL: &str = "cancel";
    pub const HEADER_PANEL: &str = "header_panel";
    pub const HEADER_IMAGE: &str = "header_image";

    // Added at run time.
    /// The menu of the template buttons. Its items: the prefix of the menu (before or after
    /// the file), then the number of the template, `TEMPLATE_EDIT` or `TEMPLATE_SEPARATOR`.
    pub const TEMPLATES_POPUP: &str = "templates_popup";
    pub const TEMPLATE_BEFORE_PREFIX: &str = "template_before_";
    pub const TEMPLATE_AFTER_PREFIX: &str = "template_after_";
    pub const TEMPLATE_EDIT: &str = "edit";
    pub const TEMPLATE_SEPARATOR: &str = "separator";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            min_width: 375,
            min_height: 388,
            stay_on_top: true,
            key_preview: true,
            ..Default::default()
        }),
        Rect::new(0, 0, 480, 396),
    );
    form.child(
        id::PAGES,
        Kind::Tabs(Tabs {
            active_page: id::OPTIONS_PAGE.into(),
            tab_height: 6,
            tab_width: 6,
            hidden: true,
            ..Default::default()
        }),
        Rect::new(0, 49, 480, 313),
        |c| {
            c.align = Align::Fill;
            c.tab_order = Some(0);
            c.tab_stop = Some(false);
            c.child(
                id::START_PAGE,
                Kind::TabPage(TabPage { tab_visible: false, ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::PROTOCOL_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::PROTOCOL_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(120, 0, 352, 145),
                        |c| {
                            c.anchors =
                                Anchors { left: true, top: true, right: true, bottom: false };
                            c.tab_order = Some(1);
                            c.child(
                                id::PROTOCOL_INFO,
                                Kind::Label(Label {
                                    caption: tr(t::PROTOCOL_INFO),
                                    word_wrap: true,
                                    transparent: true,
                                    accel: false,
                                    ..Default::default()
                                }),
                                Rect::new(102, 36, 238, 97),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                },
                            );
                            c.child(
                                id::PROTOCOL_LINE,
                                Kind::Line(Line { shape: LineShape::Left, ..Default::default() }),
                                Rect::new(90, 17, 7, 117),
                                |_| {},
                            );
                            c.child(
                                id::PROTOCOL_HEADING,
                                Kind::Label(Label {
                                    caption: tr(t::PROTOCOL_INFO),
                                    align: HAlign::Center,
                                    transparent: true,
                                    accel: false,
                                    ..Default::default()
                                }),
                                Rect::new(102, 18, 232, 13),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                    c.font.bold = true;
                                },
                            );
                            c.child(
                                id::PROTOCOL_AUTOBIN,
                                Kind::RadioButton(RadioButton {
                                    caption: tr(t::PROTOCOL_AUTOBIN),
                                    ..Default::default()
                                }),
                                Rect::new(9, 36, 70, 16),
                                |c| {
                                    c.tab_order = Some(1);
                                },
                            );
                            c.child(
                                id::PROTOCOL_BINARY,
                                Kind::RadioButton(RadioButton {
                                    caption: tr(t::PROTOCOL_BINARY),
                                    ..Default::default()
                                }),
                                Rect::new(9, 72, 70, 16),
                                |c| {
                                    c.enabled = false;
                                    c.tab_order = Some(3);
                                },
                            );
                            c.child(
                                id::PROTOCOL_TEXT,
                                Kind::RadioButton(RadioButton {
                                    caption: tr(t::PROTOCOL_TEXT),
                                    checked: true,
                                    ..Default::default()
                                }),
                                Rect::new(9, 18, 70, 16),
                                |c| {
                                    c.tab_order = Some(0);
                                    c.tab_stop = Some(true);
                                },
                            );
                            c.child(
                                id::PROTOCOL_DIDADIT,
                                Kind::RadioButton(RadioButton {
                                    caption: tr(t::PROTOCOL_DIDADIT),
                                    ..Default::default()
                                }),
                                Rect::new(9, 54, 70, 16),
                                |c| {
                                    c.tab_order = Some(2);
                                },
                            );
                        },
                    );
                    c.child(
                        id::SEND_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::SEND_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 109, 145),
                        |c| {
                            c.tab_order = Some(0);
                            c.child(
                                id::SEND_FILES,
                                Kind::RadioButton(RadioButton {
                                    caption: tr(t::SEND_FILES),
                                    checked: true,
                                    ..Default::default()
                                }),
                                Rect::new(9, 18, 94, 17),
                                |c| {
                                    c.tab_order = Some(0);
                                    c.tab_stop = Some(true);
                                },
                            );
                            c.child(
                                id::SEND_TEXT,
                                Kind::RadioButton(RadioButton {
                                    caption: tr(t::SEND_TEXT),
                                    ..Default::default()
                                }),
                                Rect::new(9, 36, 94, 17),
                                |c| {
                                    c.tab_order = Some(1);
                                },
                            );
                        },
                    );
                    c.child(
                        id::QUEUE_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::QUEUE_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(0, 150, 472, 146),
                        |c| {
                            c.anchors = Anchors::ALL;
                            c.tab_order = Some(2);
                            c.child(
                                id::QUEUE_PAGES,
                                Kind::Stack(Stack { page_index: 2 }),
                                Rect::new(6, 18, 460, 122),
                                |c| {
                                    c.anchors = Anchors::ALL;
                                    c.tab_order = Some(0);
                                    c.child("", Kind::StackPage, Rect::new(0, 0, 0, 0), |c| {
                                        c.child(
                                            id::QUEUE_DELETE,
                                            Kind::Button(Button {
                                                caption: tr(t::QUEUE_DELETE),
                                                ..Default::default()
                                            }),
                                            Rect::new(6, 97, 79, 23),
                                            |c| {
                                                c.anchors = Anchors {
                                                    left: true,
                                                    top: false,
                                                    right: false,
                                                    bottom: true,
                                                };
                                                c.enabled = false;
                                                c.tab_order = Some(1);
                                            },
                                        );
                                        c.child(
                                            id::QUEUE,
                                            Kind::ListBox(ListBox {
                                                extended_select: false,
                                                item_height: 13,
                                                ..Default::default()
                                            }),
                                            Rect::new(6, 0, 448, 92),
                                            |c| {
                                                c.anchors = Anchors::ALL;
                                                c.tab_order = Some(0);
                                            },
                                        );
                                    });
                                    c.child("", Kind::StackPage, Rect::new(0, 0, 0, 0), |c| {
                                        c.child(
                                            id::QUEUE_EMPTY,
                                            Kind::Label(Label {
                                                caption: tr(t::QUEUE_EMPTY),
                                                align: HAlign::Center,
                                                valign: VAlign::Center,
                                                ..Default::default()
                                            }),
                                            Rect::new(15, 18, 425, 83),
                                            |c| {
                                                c.anchors = Anchors::ALL;
                                                c.font.color = Rgb::new(128, 128, 128);
                                            },
                                        );
                                    });
                                    c.child("", Kind::StackPage, Rect::new(0, 0, 0, 0), |c| {
                                        c.child(
                                            id::NOT_CONNECTED,
                                            Kind::Label(Label {
                                                caption: tr(t::NOT_CONNECTED),
                                                align: HAlign::Center,
                                                valign: VAlign::Center,
                                                ..Default::default()
                                            }),
                                            Rect::new(18, 18, 419, 83),
                                            |c| {
                                                c.anchors = Anchors::ALL;
                                            },
                                        );
                                    });
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                id::FILES_PAGE,
                Kind::TabPage(TabPage {
                    tab_visible: false,
                    image_index: Some(1),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::FILES_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::FILES_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 472, 296),
                        |c| {
                            c.anchors = Anchors::ALL;
                            c.tab_order = Some(0);
                            c.child(
                                id::FILES,
                                Kind::ListBox(ListBox {
                                    multi_select: true,
                                    sorted: true,
                                    item_height: 13,
                                    ..Default::default()
                                }),
                                Rect::new(12, 18, 448, 242),
                                |c| {
                                    c.anchors = Anchors::ALL;
                                    c.tab_order = Some(0);
                                },
                            );
                            c.child(
                                id::ADD_FILE,
                                Kind::Button(Button {
                                    caption: tr(t::ADD_FILE),
                                    ..Default::default()
                                }),
                                Rect::new(12, 265, 79, 23),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: false,
                                        right: false,
                                        bottom: true,
                                    };
                                    c.tab_order = Some(1);
                                },
                            );
                            c.child(
                                id::REMOVE_FILE,
                                Kind::Button(Button {
                                    caption: tr(t::REMOVE_FILE),
                                    ..Default::default()
                                }),
                                Rect::new(96, 265, 79, 23),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: false,
                                        right: false,
                                        bottom: true,
                                    };
                                    c.tab_order = Some(2);
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                id::TEXT_PAGE,
                Kind::TabPage(TabPage {
                    tab_visible: false,
                    image_index: Some(2),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::TEXT_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::TEXT_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 472, 296),
                        |c| {
                            c.anchors = Anchors::ALL;
                            c.tab_order = Some(0);
                            c.child(
                                id::TEXT,
                                Kind::Edit(Edit {
                                    multiline: true,
                                    scroll_bars: ScrollBars::Both,
                                    word_wrap: false,
                                    hide_selection: false,
                                    auto_select: false,
                                    ..Default::default()
                                }),
                                Rect::new(6, 18, 460, 254),
                                |c| {
                                    c.anchors = Anchors::ALL;
                                    c.font.name = "Paxon".into();
                                    c.font.height = -12;
                                    c.tab_order = Some(0);
                                },
                            );
                            c.child(
                                id::TEXT_WORD_WRAP,
                                Kind::CheckBox(CheckBox {
                                    caption: tr(t::TEXT_WORD_WRAP),
                                    state: CheckState::Checked,
                                    ..Default::default()
                                }),
                                Rect::new(6, 275, 211, 16),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: false,
                                        right: false,
                                        bottom: true,
                                    };
                                    c.tab_order = Some(1);
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                id::OPTIONS_PAGE,
                Kind::TabPage(TabPage {
                    tab_visible: false,
                    image_index: Some(3),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::OPTION_PAGES,
                        Kind::Tabs(Tabs {
                            active_page: id::BINARY_OPTIONS_PAGE.into(),
                            tab_height: 6,
                            hidden: true,
                            bottom: true,
                            ..Default::default()
                        }),
                        Rect::new(-4, 140, 482, 163),
                        |c| {
                            c.anchors = Anchors::ALL;
                            c.tab_order = Some(1);
                            c.tab_stop = Some(false);
                            c.child(
                                id::BINARY_OPTIONS_PAGE,
                                Kind::TabPage(TabPage { tab_visible: false, ..Default::default() }),
                                Rect::new(0, 0, 0, 0),
                                |c| {
                                    c.child(
                                        id::PARTS_GROUP,
                                        Kind::GroupBox(GroupBox {
                                            caption: tr(t::PARTS_GROUP),
                                            ..Default::default()
                                        }),
                                        Rect::new(0, 0, 472, 152),
                                        |c| {
                                            c.anchors = Anchors::ALL;
                                            c.tab_order = Some(0);
                                            c.child(
                                                id::PART_SIZE_UNIT,
                                                Kind::Label(Label {
                                                    caption: tr(t::PART_SIZE_UNIT),
                                                    align: HAlign::Right,
                                                    ..Default::default()
                                                }),
                                                Rect::new(206, 19, 16, 13),
                                                |_| {},
                                            );
                                            c.child(
                                                id::PART_SIZE_LABEL,
                                                Kind::Label(Label {
                                                    caption: tr(t::PART_SIZE_LABEL),
                                                    align: HAlign::Right,
                                                    focus_control: Some(id::PART_SIZE.into()),
                                                    ..Default::default()
                                                }),
                                                Rect::new(79, 19, 70, 13),
                                                |_| {},
                                            );
                                            c.child(
                                                id::SPLIT,
                                                Kind::CheckBox(CheckBox {
                                                    caption: tr(t::SPLIT),
                                                    ..Default::default()
                                                }),
                                                Rect::new(12, 18, lang.pick(61, 61, 66), 17),
                                                |c| {
                                                    c.tab_order = Some(0);
                                                },
                                            );
                                            c.child(
                                                id::PART_SIZE_UPDOWN,
                                                Kind::UpDown(UpDown {
                                                    buddy: Some(id::PART_SIZE.into()),
                                                    min: 5,
                                                    max: 10240,
                                                    position: 32,
                                                    increment: 4,
                                                    thousands: false,
                                                }),
                                                Rect::new(193, 16, 12, 20),
                                                |c| {
                                                    c.tab_order = Some(2);
                                                },
                                            );
                                            c.child(
                                                id::PART_SIZE,
                                                Kind::Edit(Edit {
                                                    text: "32".into(),
                                                    multiline: true,
                                                    word_wrap: false,
                                                    want_returns: false,
                                                    max_length: 5,
                                                    auto_select: false,
                                                    numbers_only: true,
                                                    align: HAlign::Right,
                                                    exit_events: true,
                                                    ..Default::default()
                                                }),
                                                Rect::new(156, 16, 37, 20),
                                                |c| {
                                                    c.tab_order = Some(1);
                                                },
                                            );
                                            c.child(
                                                id::PARTS,
                                                Kind::ListView(ListView {
                                                    columns: vec![
                                                        Column {
                                                            caption: tr(t::PARTS_COLUMN_1),
                                                            width: 160,
                                                            min_width: 40,
                                                            ..Default::default()
                                                        },
                                                        Column {
                                                            caption: tr(t::PARTS_COLUMN_2),
                                                            width: 54,
                                                            min_width: 40,
                                                            align: HAlign::Right,
                                                            ..Default::default()
                                                        },
                                                        Column {
                                                            caption: tr(t::PARTS_GROUP),
                                                            width: 54,
                                                            min_width: 40,
                                                            align: HAlign::Right,
                                                            ..Default::default()
                                                        },
                                                        Column {
                                                            caption: tr(t::PARTS_COLUMN_4),
                                                            width: 156,
                                                            min_width: 40,
                                                            ..Default::default()
                                                        },
                                                    ],
                                                    row_select: true,
                                                    read_only: true,
                                                    hide_selection: false,
                                                    double_click_events: true,
                                                    ..Default::default()
                                                }),
                                                Rect::new(12, 42, 448, 74),
                                                |c| {
                                                    c.anchors = Anchors::ALL;
                                                    c.tab_order = Some(3);
                                                },
                                            );
                                            c.child(
                                                id::PARTS_PROPERTIES,
                                                Kind::Button(Button {
                                                    caption: tr(t::PARTS_PROPERTIES),
                                                    ..Default::default()
                                                }),
                                                Rect::new(12, 121, 79, 23),
                                                |c| {
                                                    c.anchors = Anchors {
                                                        left: true,
                                                        top: false,
                                                        right: false,
                                                        bottom: true,
                                                    };
                                                    c.enabled = false;
                                                    c.tab_order = Some(4);
                                                },
                                            );
                                        },
                                    );
                                },
                            );
                            c.child(
                                id::TEXT_OPTIONS_PAGE,
                                Kind::TabPage(TabPage {
                                    tab_visible: false,
                                    image_index: Some(1),
                                    ..Default::default()
                                }),
                                Rect::new(0, 0, 0, 0),
                                |c| {
                                    c.child(
                                        id::WORD_WRAP_GROUP,
                                        Kind::GroupBox(GroupBox {
                                            caption: tr(t::WORD_WRAP_GROUP),
                                            ..Default::default()
                                        }),
                                        Rect::new(240, 0, 229, 67),
                                        |c| {
                                            c.enabled = false;
                                            c.tab_order = Some(0);
                                            c.child(
                                                id::WORD_WRAP_UNIT,
                                                Kind::Label(Label {
                                                    caption: tr(t::WORD_WRAP_UNIT),
                                                    transparent: true,
                                                    ..Default::default()
                                                }),
                                                Rect::new(149, 29, 39, 13),
                                                |c| {
                                                    c.enabled = false;
                                                },
                                            );
                                            c.child(
                                                id::WORD_WRAP,
                                                Kind::CheckBox(CheckBox {
                                                    caption: tr(t::WORD_WRAP),
                                                    ..Default::default()
                                                }),
                                                Rect::new(12, 25, 85, 22),
                                                |c| {
                                                    c.enabled = false;
                                                    c.tab_order = Some(0);
                                                    c.tab_stop = Some(false);
                                                },
                                            );
                                            c.child(
                                                id::WORD_WRAP_UPDOWN,
                                                Kind::UpDown(UpDown {
                                                    buddy: Some(id::WORD_WRAP_WIDTH.into()),
                                                    ..Default::default()
                                                }),
                                                Rect::new(131, 26, 12, 20),
                                                |c| {
                                                    c.enabled = false;
                                                    c.tab_order = Some(1);
                                                },
                                            );
                                            c.child(
                                                id::WORD_WRAP_WIDTH,
                                                Kind::Edit(Edit {
                                                    text: "0".into(),
                                                    multiline: true,
                                                    auto_select: false,
                                                    align: HAlign::Right,
                                                    ..Default::default()
                                                }),
                                                Rect::new(102, 26, 29, 20),
                                                |c| {
                                                    c.enabled = false;
                                                    c.color = color::BTN_FACE;
                                                    c.tab_order = Some(2);
                                                },
                                            );
                                        },
                                    );
                                },
                            );
                        },
                    );
                    c.child(
                        id::MAILBOX_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::MAILBOX_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 472, 139),
                        |c| {
                            c.anchors =
                                Anchors { left: true, top: true, right: true, bottom: false };
                            c.tab_order = Some(0);
                            c.child(
                                id::SEND_TEXT_BEFORE,
                                Kind::CheckBox(CheckBox {
                                    caption: tr(t::SEND_TEXT_BEFORE),
                                    ..Default::default()
                                }),
                                Rect::new(12, 18, 97, 17),
                                |c| {
                                    c.tab_order = Some(0);
                                },
                            );
                            c.child(
                                id::SEND_TEXT_AFTER,
                                Kind::CheckBox(CheckBox {
                                    caption: tr(t::SEND_TEXT_AFTER),
                                    ..Default::default()
                                }),
                                Rect::new(12, 78, 97, 17),
                                |c| {
                                    c.tab_order = Some(2);
                                },
                            );
                            c.child(
                                id::TEXT_BEFORE,
                                Kind::Edit(Edit {
                                    multiline: true,
                                    scroll_bars: ScrollBars::Vertical,
                                    word_wrap: false,
                                    auto_select: false,
                                    ..Default::default()
                                }),
                                Rect::new(114, 18, 341, 54),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                    c.enabled = false;
                                    c.font.name = "Paxon Small".into();
                                    c.font.height = -9;
                                    c.tab_order = Some(1);
                                },
                            );
                            c.child(
                                id::TEXT_AFTER,
                                Kind::Edit(Edit {
                                    multiline: true,
                                    scroll_bars: ScrollBars::Vertical,
                                    word_wrap: false,
                                    auto_select: false,
                                    ..Default::default()
                                }),
                                Rect::new(114, 78, 341, 54),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                    c.enabled = false;
                                    c.font.name = "Paxon Small".into();
                                    c.font.height = -9;
                                    c.tab_order = Some(3);
                                },
                            );
                            c.child(
                                id::TEMPLATES_BEFORE,
                                Kind::Button(Button {
                                    caption: tr(t::TEMPLATES_BEFORE),
                                    glyph: Some("templates".into()),
                                    ..Default::default()
                                }),
                                Rect::new(30, 36, 75, 23),
                                |c| {
                                    c.enabled = false;
                                    c.tab_order = Some(4);
                                    c.mouse_events = true;
                                },
                            );
                            c.child(
                                id::TEMPLATES_AFTER,
                                Kind::Button(Button {
                                    caption: tr(t::TEMPLATES_AFTER),
                                    glyph: Some("templates".into()),
                                    ..Default::default()
                                }),
                                Rect::new(30, 96, 75, 23),
                                |c| {
                                    c.enabled = false;
                                    c.tab_order = Some(5);
                                    c.mouse_events = true;
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                id::PGP_PAGE,
                Kind::TabPage(TabPage {
                    tab_visible: false,
                    image_index: Some(4),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        id::PGP_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::PGP_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(0, 0, 472, 133),
                        |c| {
                            c.anchors =
                                Anchors { left: true, top: true, right: true, bottom: false };
                            c.tab_order = Some(0);
                            c.child(
                                id::PGP_KEY_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::PGP_KEY_LABEL),
                                    ..Default::default()
                                }),
                                Rect::new(12, 39, 87, 13),
                                |c| {
                                    c.enabled = false;
                                },
                            );
                            c.child(
                                id::PGP_PASSPHRASE_NOTE,
                                Kind::Label(Label {
                                    caption: tr(t::PGP_PASSPHRASE_NOTE),
                                    word_wrap: true,
                                    ..Default::default()
                                }),
                                Rect::new(12, 87, 448, 30),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                    c.enabled = false;
                                },
                            );
                            c.child(
                                id::PGP_SIGN,
                                Kind::CheckBox(CheckBox {
                                    caption: tr(t::PGP_SIGN),
                                    ..Default::default()
                                }),
                                Rect::new(12, 18, 97, 17),
                                |c| {
                                    c.tab_order = Some(0);
                                },
                            );
                            c.child(
                                id::PGP_KEY,
                                Kind::ComboBox(ComboBox {
                                    style: ComboStyle::DropDownList,
                                    ..Default::default()
                                }),
                                Rect::new(12, 54, 448, 21),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                    c.enabled = false;
                                    c.tab_order = Some(1);
                                },
                            );
                        },
                    );
                    c.child(
                        id::PGP_INFO_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::PGP_INFO_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(0, 204, 472, 92),
                        |c| {
                            c.anchors = Anchors::ALL;
                            c.tab_order = Some(1);
                            c.child(
                                id::PGP_INFO,
                                Kind::Label(Label {
                                    caption: "-".into(),
                                    valign: VAlign::Center,
                                    word_wrap: true,
                                    transparent: true,
                                    ..Default::default()
                                }),
                                Rect::new(12, 13, 443, 70),
                                |c| {
                                    c.anchors = Anchors::ALL;
                                },
                            );
                        },
                    );
                    c.child(
                        id::PGP_OPTIONS_GROUP,
                        Kind::GroupBox(GroupBox {
                            caption: tr(t::PGP_OPTIONS_GROUP),
                            ..Default::default()
                        }),
                        Rect::new(0, 138, 472, 61),
                        |c| {
                            c.anchors =
                                Anchors { left: true, top: true, right: true, bottom: false };
                            c.tab_order = Some(2);
                            c.child(
                                id::PGP_COMMENT_LABEL,
                                Kind::Label(Label {
                                    caption: tr(t::PGP_COMMENT_LABEL),
                                    ..Default::default()
                                }),
                                Rect::new(12, 15, 56, 13),
                                |_| {},
                            );
                            c.child(
                                id::PGP_COMMENT,
                                Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                                Rect::new(12, 30, 443, 21),
                                |c| {
                                    c.anchors = Anchors {
                                        left: true,
                                        top: true,
                                        right: true,
                                        bottom: false,
                                    };
                                    c.tab_order = Some(0);
                                },
                            );
                        },
                    );
                },
            );
        },
    );
    form.child(
        id::BUTTON_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
        Rect::new(0, 362, 480, 34),
        |c| {
            c.align = Align::Bottom;
            c.tab_order = Some(1);
            c.child(
                id::BUTTON_LINE,
                Kind::Line(Line { shape: LineShape::Top, ..Default::default() }),
                Rect::new(0, 0, 480, 3),
                |c| {
                    c.align = Align::Top;
                },
            );
            c.child(
                id::DONE,
                Kind::Button(Button { caption: tr(t::DONE), ..Default::default() }),
                Rect::new(396, 7, 79, 23),
                |c| {
                    c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
                    c.enabled = false;
                    c.tab_order = Some(3);
                },
            );
            c.child(
                id::NEXT,
                Kind::Button(Button { caption: tr(t::NEXT), default: true, ..Default::default() }),
                Rect::new(306, 7, 79, 23),
                |c| {
                    c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::BACK,
                Kind::Button(Button { caption: tr(t::BACK), ..Default::default() }),
                Rect::new(222, 7, 79, 23),
                |c| {
                    c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::CANCEL,
                Kind::Button(Button {
                    caption: tr(t::CANCEL),
                    cancel: true,
                    dialog_result: DialogResult::Cancel,
                    ..Default::default()
                }),
                Rect::new(132, 7, 79, 23),
                |c| {
                    c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
                    c.tab_order = Some(2);
                },
            );
        },
    );
    form.child(
        id::HEADER_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
        Rect::new(0, 0, 480, 49),
        |c| {
            c.align = Align::Top;
            c.color = Rgb::new(171, 171, 171);
            c.tab_order = Some(2);
            c.child(
                id::HEADER_IMAGE,
                Kind::Image(Image { stretch: true, ..Default::default() }),
                Rect::new(0, 0, 480, 49),
                |c| {
                    c.align = Align::Fill;
                },
            );
        },
    );
    form.layout(fonts);
    form
}
