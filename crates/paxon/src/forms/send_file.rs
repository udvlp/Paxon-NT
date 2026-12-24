//! The wizard that sends files and texts.

use super::dsl::{
    anchor, button, cancel, check, combo, ctl, edit, group, label, line, panel, radio, window,
};
use i18n::Language;
use i18n::form::send_file as t;
use widgets::form::{Align, Anchors};
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb, color};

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
    pub const PROTOCOL_7PLUS: &str = "protocol_7plus";
    pub const PROTOCOL_GOTEXT: &str = "protocol_gotext";
    pub const PROTOCOL_YAPP: &str = "protocol_yapp";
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
    pub const SHRINK_PICTURE: &str = "shrink_picture";
    pub const PASTE_PICTURE: &str = "paste_picture";
    pub const ZIP: &str = "zip";
    pub const SIZE: &str = "size";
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
    pub const TOP_SPACE: &str = "top_space";
    pub const BUTTON_PANEL: &str = "button_panel";
    pub const BUTTON_LINE: &str = "button_line";
    pub const DONE: &str = "done";
    pub const NEXT: &str = "next";
    pub const BACK: &str = "back";
    pub const CANCEL: &str = "cancel";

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
    window(
        id::FORM,
        480,
        355,
        Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            min_width: 475,
            min_height: 345,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        ctl(
            id::PAGES,
            Kind::Tabs(Tabs {
                active_page: id::OPTIONS_PAGE.into(),
                tab_height: 6,
                tab_width: 6,
                hidden: true,
                ..Default::default()
            }),
        )
        .at(0, 6, 480, 313)
        .align(Align::Fill)
        .tab(0)
        .no_tab_stop()
        .children([
            ctl(
                id::START_PAGE,
                Kind::TabPage(TabPage { tab_visible: false, ..Default::default() }),
            )
            .children([
                group(id::PROTOCOL_GROUP, tr(t::PROTOCOL_GROUP))
                    .at(120, 0, 350, 145)
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(1)
                    .children([
                        label(id::PROTOCOL_INFO, tr(t::PROTOCOL_INFO))
                            .no_accel()
                            .transparent()
                            .wrap()
                            .at(102, 36, 238, 97)
                            .anchors(anchor::LEFT_TOP_RIGHT),
                        line(id::PROTOCOL_LINE, LineShape::Left).at(90, 17, 7, 117),
                        label(id::PROTOCOL_HEADING, tr(t::PROTOCOL_INFO))
                            .text_align(HAlign::Center, VAlign::Top)
                            .no_accel()
                            .transparent()
                            .at(102, 18, 232, 13)
                            .anchors(anchor::LEFT_TOP_RIGHT)
                            .bold(),
                        radio(id::PROTOCOL_AUTOBIN, tr(t::PROTOCOL_AUTOBIN))
                            .at(9, 38, 70, 16)
                            .tab(1),
                        radio(id::PROTOCOL_7PLUS, tr(t::PROTOCOL_7PLUS)).at(9, 78, 70, 16).tab(3),
                        radio(id::PROTOCOL_GOTEXT, tr(t::PROTOCOL_GOTEXT)).at(9, 98, 70, 16).tab(4),
                        radio(id::PROTOCOL_YAPP, tr(t::PROTOCOL_YAPP)).at(9, 118, 70, 16).tab(5),
                        radio(id::PROTOCOL_TEXT, tr(t::PROTOCOL_TEXT))
                            .checked()
                            .at(9, 18, 70, 16)
                            .tab(0)
                            .tab_stop(true),
                        radio(id::PROTOCOL_DIDADIT, tr(t::PROTOCOL_DIDADIT))
                            .at(9, 58, 70, 16)
                            .tab(2),
                    ]),
                group(id::SEND_GROUP, tr(t::SEND_GROUP)).at(2, 0, 112, 145).tab(0).children([
                    radio(id::SEND_FILES, tr(t::SEND_FILES))
                        .checked()
                        .at(9, 18, 94, 17)
                        .tab(0)
                        .tab_stop(true),
                    radio(id::SEND_TEXT, tr(t::SEND_TEXT)).at(9, 38, 97, 17).tab(1),
                ]),
                group(id::QUEUE_GROUP, tr(t::QUEUE_GROUP))
                    .at(2, 150, 468, 146)
                    .anchors(Anchors::ALL)
                    .tab(2)
                    .children([ctl(id::QUEUE_PAGES, Kind::Stack(Stack { page_index: 2 }))
                        .at(6, 18, 456, 122)
                        .anchors(Anchors::ALL)
                        .tab(0)
                        .children([
                            ctl("", Kind::StackPage).children([
                                button(id::QUEUE_DELETE, tr(t::QUEUE_DELETE))
                                    .at(6, 97, 99, 23)
                                    .anchors(anchor::LEFT_BOTTOM)
                                    .disabled()
                                    .tab(1),
                                ctl(
                                    id::QUEUE,
                                    Kind::ListBox(ListBox {
                                        extended_select: false,
                                        item_height: 13,
                                        ..Default::default()
                                    }),
                                )
                                .at(6, 0, 448, 92)
                                .anchors(Anchors::ALL)
                                .tab(0),
                            ]),
                            ctl("", Kind::StackPage).children([label(
                                id::QUEUE_EMPTY,
                                tr(t::QUEUE_EMPTY),
                            )
                            .text_align(HAlign::Center, VAlign::Center)
                            .at(15, 18, 425, 83)
                            .anchors(Anchors::ALL)
                            .font_color(Rgb::new(128, 128, 128))]),
                            ctl("", Kind::StackPage).children([label(
                                id::NOT_CONNECTED,
                                tr(t::NOT_CONNECTED),
                            )
                            .text_align(HAlign::Center, VAlign::Center)
                            .at(18, 18, 419, 83)
                            .anchors(Anchors::ALL)]),
                        ])]),
            ]),
            ctl(
                id::FILES_PAGE,
                Kind::TabPage(TabPage {
                    tab_visible: false,
                    image_index: Some(1),
                    ..Default::default()
                }),
            )
            .children([group(id::FILES_GROUP, tr(t::FILES_GROUP))
                .at(2, 0, 468, 296)
                .anchors(Anchors::ALL)
                .tab(0)
                .children([
                    ctl(
                        id::FILES,
                        Kind::ListBox(ListBox {
                            multi_select: true,
                            sorted: true,
                            item_height: 13,
                            ..Default::default()
                        }),
                    )
                    .at(12, 18, 448, 197)
                    .anchors(Anchors::ALL)
                    .tab(0),
                    button(id::ADD_FILE, tr(t::ADD_FILE))
                        .at(12, 220, 79, 23)
                        .anchors(anchor::LEFT_BOTTOM)
                        .tab(1),
                    button(id::REMOVE_FILE, tr(t::REMOVE_FILE))
                        .at(96, 220, 79, 23)
                        .anchors(anchor::LEFT_BOTTOM)
                        .tab(2),
                    // not in Paxon 3: pictures, ZIP and how long it takes
                    button(id::SHRINK_PICTURE, tr(t::SHRINK_PICTURE))
                        .at(180, 220, 132, 23)
                        .anchors(anchor::LEFT_BOTTOM)
                        .disabled()
                        .tab(3),
                    button(id::PASTE_PICTURE, tr(t::PASTE_PICTURE))
                        .at(317, 220, 132, 23)
                        .anchors(anchor::LEFT_BOTTOM)
                        .tab(4),
                    check(id::ZIP, tr(t::ZIP))
                        .at(12, 250, 437, 17)
                        .anchors(anchor::LEFT_BOTTOM)
                        .tab(5),
                    label(id::SIZE, String::new())
                        .transparent()
                        .no_accel()
                        .at(12, 274, 448, 13)
                        .anchors(anchor::LEFT_RIGHT_BOTTOM),
                ])]),
            ctl(
                id::TEXT_PAGE,
                Kind::TabPage(TabPage {
                    tab_visible: false,
                    image_index: Some(2),
                    ..Default::default()
                }),
            )
            .children([group(id::TEXT_GROUP, tr(t::TEXT_GROUP))
                .at(2, 0, 468, 296)
                .anchors(Anchors::ALL)
                .tab(0)
                .children([
                    ctl(
                        id::TEXT,
                        Kind::Edit(Edit {
                            multiline: true,
                            scroll_bars: ScrollBars::Both,
                            word_wrap: false,
                            hide_selection: false,
                            auto_select: false,
                            ..Default::default()
                        }),
                    )
                    .at(6, 18, 456, 252)
                    .anchors(Anchors::ALL)
                    .font("Paxon", -12)
                    .tab(0),
                    check(id::TEXT_WORD_WRAP, tr(t::TEXT_WORD_WRAP))
                        .state(CheckState::Checked)
                        .at(6, 274, 211, 16)
                        .anchors(anchor::LEFT_BOTTOM)
                        .tab(1),
                ])]),
            ctl(
                id::OPTIONS_PAGE,
                Kind::TabPage(TabPage {
                    tab_visible: false,
                    image_index: Some(3),
                    ..Default::default()
                }),
            )
            .children([
                ctl(
                    id::OPTION_PAGES,
                    Kind::Tabs(Tabs {
                        active_page: id::BINARY_OPTIONS_PAGE.into(),
                        tab_height: 6,
                        hidden: true,
                        bottom: true,
                        ..Default::default()
                    }),
                )
                .at(-2, 140, 478, 163)
                .anchors(Anchors::ALL)
                .tab(1)
                .no_tab_stop()
                .children([
                    ctl(
                        id::BINARY_OPTIONS_PAGE,
                        Kind::TabPage(TabPage { tab_visible: false, ..Default::default() }),
                    )
                    .children([group(id::PARTS_GROUP, tr(t::PARTS_GROUP))
                        .at(0, 0, 468, 152)
                        .anchors(Anchors::ALL)
                        .tab(0)
                        .children([
                            label(id::PART_SIZE_UNIT, tr(t::PART_SIZE_UNIT))
                                .text_align(HAlign::Right, VAlign::Top)
                                .at(206, 21, 16, 13),
                            label(id::PART_SIZE_LABEL, tr(t::PART_SIZE_LABEL))
                                .text_align(HAlign::Right, VAlign::Top)
                                .focus(id::PART_SIZE)
                                .at(67, 21, 82, 13),
                            check(id::SPLIT, tr(t::SPLIT))
                                .at(12, 20, lang.pick(61, 61, 70, 70, 70, 70, 70), 17)
                                .tab(0),
                            ctl(
                                id::PART_SIZE_UPDOWN,
                                Kind::UpDown(UpDown {
                                    buddy: Some(id::PART_SIZE.into()),
                                    min: 5,
                                    max: 10240,
                                    position: 32,
                                    increment: 4,
                                    thousands: false,
                                }),
                            )
                            .at(193, 18, 12, 20)
                            .tab(2),
                            ctl(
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
                            )
                            .at(156, 18, 37, 20)
                            .tab(1),
                            ctl(
                                id::PARTS,
                                Kind::ListView(ListView {
                                    columns: vec![
                                        Column {
                                            caption: tr(t::PARTS_COLUMN_1),
                                            width: 150,
                                            min_width: 40,
                                            ..Default::default()
                                        },
                                        Column {
                                            caption: tr(t::PARTS_COLUMN_2),
                                            width: 76,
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
                                            width: 144,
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
                            )
                            .at(12, 44, 448, 74)
                            .anchors(Anchors::ALL)
                            .tab(3),
                            button(id::PARTS_PROPERTIES, tr(t::PARTS_PROPERTIES))
                                .at(12, 123, lang.pick(79, 79, 79, 79, 79, 79, 89), 23)
                                .anchors(anchor::LEFT_BOTTOM)
                                .disabled()
                                .tab(4),
                        ])]),
                    ctl(
                        id::TEXT_OPTIONS_PAGE,
                        Kind::TabPage(TabPage {
                            tab_visible: false,
                            image_index: Some(1),
                            ..Default::default()
                        }),
                    )
                    .children([group(
                        id::WORD_WRAP_GROUP,
                        tr(t::WORD_WRAP_GROUP),
                    )
                    .at(240, 0, 228, 67)
                    .disabled()
                    .tab(0)
                    .children([
                        label(id::WORD_WRAP_UNIT, tr(t::WORD_WRAP_UNIT))
                            .transparent()
                            .at(152, 29, 70, 13)
                            .disabled(),
                        check(id::WORD_WRAP, tr(t::WORD_WRAP))
                            .at(12, 25, 90, 22)
                            .disabled()
                            .tab(0)
                            .no_tab_stop(),
                        ctl(
                            id::WORD_WRAP_UPDOWN,
                            Kind::UpDown(UpDown {
                                buddy: Some(id::WORD_WRAP_WIDTH.into()),
                                ..Default::default()
                            }),
                        )
                        .at(134, 26, 12, 20)
                        .disabled()
                        .tab(1),
                        ctl(
                            id::WORD_WRAP_WIDTH,
                            Kind::Edit(Edit {
                                text: "0".into(),
                                multiline: true,
                                auto_select: false,
                                align: HAlign::Right,
                                ..Default::default()
                            }),
                        )
                        .at(105, 26, 29, 20)
                        .disabled()
                        .color(color::BTN_FACE)
                        .tab(2),
                    ])]),
                ]),
                group(id::MAILBOX_GROUP, tr(t::MAILBOX_GROUP))
                    .at(2, 0, 468, 139)
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(0)
                    .children([
                        check(id::SEND_TEXT_BEFORE, tr(t::SEND_TEXT_BEFORE))
                            .at(12, 18, 97, 17)
                            .tab(0),
                        check(id::SEND_TEXT_AFTER, tr(t::SEND_TEXT_AFTER))
                            .at(12, 78, 97, 17)
                            .tab(2),
                        ctl(
                            id::TEXT_BEFORE,
                            Kind::Edit(Edit {
                                multiline: true,
                                scroll_bars: ScrollBars::Vertical,
                                word_wrap: false,
                                auto_select: false,
                                ..Default::default()
                            }),
                        )
                        .at(114, 18, 341, 54)
                        .anchors(anchor::LEFT_TOP_RIGHT)
                        .disabled()
                        .font("Paxon Small", -9)
                        .tab(1),
                        ctl(
                            id::TEXT_AFTER,
                            Kind::Edit(Edit {
                                multiline: true,
                                scroll_bars: ScrollBars::Vertical,
                                word_wrap: false,
                                auto_select: false,
                                ..Default::default()
                            }),
                        )
                        .at(114, 78, 341, 54)
                        .anchors(anchor::LEFT_TOP_RIGHT)
                        .disabled()
                        .font("Paxon Small", -9)
                        .tab(3),
                        ctl(
                            id::TEMPLATES_BEFORE,
                            Kind::Button(Button {
                                caption: tr(t::TEMPLATES_BEFORE),
                                glyph: Some("templates".into()),
                                ..Default::default()
                            }),
                        )
                        .at(30, 39, 75, 23)
                        .disabled()
                        .tab(4)
                        .mouse_events(),
                        ctl(
                            id::TEMPLATES_AFTER,
                            Kind::Button(Button {
                                caption: tr(t::TEMPLATES_AFTER),
                                glyph: Some("templates".into()),
                                ..Default::default()
                            }),
                        )
                        .at(30, 99, 75, 23)
                        .disabled()
                        .tab(5)
                        .mouse_events(),
                    ]),
            ]),
            ctl(
                id::PGP_PAGE,
                Kind::TabPage(TabPage {
                    tab_visible: false,
                    image_index: Some(4),
                    ..Default::default()
                }),
            )
            .children([
                group(id::PGP_GROUP, tr(t::PGP_GROUP))
                    .at(2, 0, 468, 133)
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(0)
                    .children([
                        label(id::PGP_KEY_LABEL, tr(t::PGP_KEY_LABEL))
                            .at(12, 39, 104, 13)
                            .disabled(),
                        label(id::PGP_PASSPHRASE_NOTE, tr(t::PGP_PASSPHRASE_NOTE))
                            .wrap()
                            .at(12, 91, 448, 30)
                            .anchors(anchor::LEFT_TOP_RIGHT)
                            .disabled(),
                        check(id::PGP_SIGN, tr(t::PGP_SIGN)).at(12, 18, 97, 17).tab(0),
                        combo(id::PGP_KEY, ComboStyle::DropDownList)
                            .at(12, 58, 448, 21)
                            .anchors(anchor::LEFT_TOP_RIGHT)
                            .disabled()
                            .tab(1),
                    ]),
                group(id::PGP_INFO_GROUP, tr(t::PGP_INFO_GROUP))
                    .at(2, 207, 468, 89)
                    .anchors(Anchors::ALL)
                    .tab(1)
                    .children([label(id::PGP_INFO, "-".into())
                        .text_align(HAlign::Left, VAlign::Center)
                        .transparent()
                        .wrap()
                        .at(12, 18, 443, 65)
                        .anchors(Anchors::ALL)]),
                group(id::PGP_OPTIONS_GROUP, tr(t::PGP_OPTIONS_GROUP))
                    .at(2, 138, 468, 64)
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(2)
                    .children([
                        label(id::PGP_COMMENT_LABEL, tr(t::PGP_COMMENT_LABEL)).at(12, 18, 80, 13),
                        edit(id::PGP_COMMENT)
                            .at(12, 37, 443, 21)
                            .anchors(anchor::LEFT_TOP_RIGHT)
                            .tab(0),
                    ]),
            ]),
        ]),
        // the space above the pages, which the picture of the head took in Paxon 3
        panel(id::TOP_SPACE, Edge::None).at(0, 0, 480, 6).align(Align::Top).tab(2),
        panel(id::BUTTON_PANEL, Edge::None)
            .at(0, 319, 480, 36)
            .align(Align::Bottom)
            .tab(1)
            .children([
                line(id::BUTTON_LINE, LineShape::Top).at(0, 0, 480, 3).align(Align::Top),
                button(id::DONE, tr(t::DONE))
                    .at(395, 7, 79, 23)
                    .anchors(anchor::TOP_RIGHT)
                    .disabled()
                    .tab(3),
                ctl(
                    id::NEXT,
                    Kind::Button(Button {
                        caption: tr(t::NEXT),
                        default: true,
                        ..Default::default()
                    }),
                )
                .at(305, 7, 79, 23)
                .anchors(anchor::TOP_RIGHT)
                .tab(0),
                button(id::BACK, tr(t::BACK)).at(221, 7, 79, 23).anchors(anchor::TOP_RIGHT).tab(1),
                cancel(id::CANCEL, tr(t::CANCEL))
                    .at(131, 7, 79, 23)
                    .anchors(anchor::TOP_RIGHT)
                    .tab(2),
            ]),
    ])
    .finish(fonts)
}
