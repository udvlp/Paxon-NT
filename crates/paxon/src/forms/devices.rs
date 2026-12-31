//! The settings page of the devices. A button (not in Paxon 3) starts and stops the calibration
//! of a 6PACK or SRP TNC or a PR430. For a soundmodem it opens a menu with the test signals of
//! its mode, and stops the one that is sent. It is grey for the other devices. Another button lends
//! the port of a device to another Paxon and takes it back. The list is changed with the buttons
//! on the right: a device added, removed, moved up and down (or dragged with the mouse). "Check"
//! says what is wrong with the device selected (`forms::port_check`).

use super::dsl::{B, anchor, button, ctl, group, window};
use i18n::Language;
use i18n::form::devices as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "devices";
    pub const DRIVERS_GROUP: &str = "drivers_group";
    pub const PROPERTIES: &str = "properties";
    pub const ADD: &str = "add";
    pub const REMOVE: &str = "remove";
    pub const DEVICE_LIST: &str = "device_list";
    pub const DOWN: &str = "down";
    pub const UP: &str = "up";
    pub const CALIBRATE: &str = "calibrate";
    pub const LEND: &str = "lend";
    pub const CHECK: &str = "check";
    /// The menu below the button for a soundmodem.
    pub const TEST_MENU: &str = "test_menu";
    pub const TEST_MARK: &str = "test_mark";
    pub const TEST_SPACE: &str = "test_space";
    pub const TEST_ALTERNATING: &str = "test_alternating";
    pub const TEST_BIT_ERRORS: &str = "test_bit_errors";

    /// The test signal an item of the menu sends.
    pub fn test_signal(item: &str) -> Option<paxcore::TestSignal> {
        use paxcore::TestSignal;
        Some(match item {
            TEST_MARK => TestSignal::Mark,
            TEST_SPACE => TestSignal::Space,
            TEST_ALTERNATING => TestSignal::Alternating,
            TEST_BIT_ERRORS => TestSignal::BitErrors,
            _ => return None,
        })
    }
}

/// A button of the list with the picture `glyph`; `text` is its hint.
fn icon(name: &str, glyph: &str, text: String) -> B {
    let button = Button { glyph: Some(glyph.into()), ..Default::default() };
    ctl(name, Kind::Button(button)).anchors(anchor::TOP_RIGHT).with(|c| {
        c.hint = text;
        c.show_hint = Some(true);
    })
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let items = [
        (id::TEST_MARK, t::TEST_MARK),
        (id::TEST_SPACE, t::TEST_SPACE),
        (id::TEST_ALTERNATING, t::TEST_ALTERNATING),
        (id::TEST_BIT_ERRORS, t::TEST_BIT_ERRORS),
    ]
    .map(|(name, text)| MenuItem {
        name: name.into(),
        caption: tr(text),
        visible: false,
        ..MenuItem::default()
    });
    window(
        id::FORM,
        439,
        277,
        Window {
            caption: tr(t::TITLE),
            border: Border::ToolWindow,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .children([group(id::DRIVERS_GROUP, tr(t::DRIVERS_GROUP))
        .at(6, 6, 427, 265)
        .anchors(Anchors::ALL)
        .tab(0)
        .tab_stop(true)
        .children([
            button(id::PROPERTIES, tr(t::PROPERTIES))
                .at(6, 234, 100, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(5),
            button(id::CHECK, tr(t::CHECK))
                .at(111, 234, 100, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .disabled()
                .tab(6),
            // "Stop" while the device selected calibrates or sends a test signal
            // (`DevicePage::update_buttons`)
            button(id::CALIBRATE, tr(t::CALIBRATE))
                .at(216, 234, 100, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .disabled()
                .tab(7)
                .with(move |c| {
                    c.menus = vec![PopupMenu {
                        name: id::TEST_MENU.into(),
                        images: None,
                        items: items.into(),
                    }];
                }),
            // "Take back" while the device selected is lent (`DevicePage::update_buttons`)
            button(id::LEND, tr(t::LEND))
                .at(321, 234, 100, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .disabled()
                .tab(8),
            ctl(
                id::DEVICE_LIST,
                Kind::ListView(ListView {
                    columns: vec![
                        Column {
                            caption: tr(t::DEVICE_LIST_COLUMN_1),
                            width: 100,
                            ..Default::default()
                        },
                        Column {
                            caption: tr(t::DEVICE_LIST_COLUMN_2),
                            width: 118,
                            ..Default::default()
                        },
                        // the state takes what a wider dialog gives
                        Column {
                            caption: tr(t::DEVICE_LIST_COLUMN_3),
                            width: 152,
                            min_width: 152,
                            auto_size: true,
                            ..Default::default()
                        },
                    ],
                    read_only: true,
                    // ticked: the device runs; cleared: disabled, its port left to others
                    checkboxes: true,
                    double_click_events: true,
                    movable_rows: true,
                    ..Default::default()
                }),
            )
            .at(6, 19, 387, 210)
            .anchors(Anchors::ALL)
            .tab(0),
            icon(id::ADD, "add", tr(t::ADD)).at(398, 18, 23, 23).tab(1),
            icon(id::REMOVE, "remove", tr(t::REMOVE)).at(398, 45, 23, 23).tab(2),
            icon(id::UP, "up", tr(t::UP)).at(398, 72, 23, 23).tab(3),
            icon(id::DOWN, "down", tr(t::DOWN)).at(398, 99, 23, 23).tab(4),
        ])])
    .finish(fonts)
}
