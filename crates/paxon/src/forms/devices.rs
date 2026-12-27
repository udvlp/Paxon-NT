//! The settings page of the devices. A button (not in Paxon 3) starts and stops the calibration
//! of a 6PACK or SRP TNC or a PR430. For a soundmodem it opens a menu with the test signals of
//! its mode, and stops the one that is sent. It is grey for the other devices. Another button lends
//! the port of a device to another Paxon and takes it back. The list is changed with the buttons
//! on the right: a device added, removed, moved up and down.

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
    ctl(name, Kind::Button(button)).anchors(anchor::RIGHT_BOTTOM).with(|c| {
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
                .at(6, 234, 96, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(1),
            // "Stop" while the device selected calibrates or sends a test signal
            // (`DevicePage::update_buttons`)
            button(id::CALIBRATE, tr(t::CALIBRATE))
                .at(107, 234, 96, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .disabled()
                .tab(2)
                .with(move |c| {
                    c.menus = vec![PopupMenu {
                        name: id::TEST_MENU.into(),
                        images: None,
                        items: items.into(),
                    }];
                }),
            // "Take back" while the device selected is lent (`DevicePage::update_buttons`)
            button(id::LEND, tr(t::LEND))
                .at(208, 234, 96, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .disabled()
                .tab(3),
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
                            width: 126,
                            ..Default::default()
                        },
                        // the state takes what a wider dialog gives
                        Column {
                            caption: tr(t::DEVICE_LIST_COLUMN_3),
                            width: 172,
                            min_width: 172,
                            auto_size: true,
                            ..Default::default()
                        },
                    ],
                    read_only: true,
                    // ticked: the device runs; cleared: disabled, its port left to others
                    checkboxes: true,
                    double_click_events: true,
                    ..Default::default()
                }),
            )
            .at(6, 18, 415, 211)
            .anchors(Anchors::ALL)
            .tab(0),
            icon(id::ADD, "add", tr(t::ADD)).at(317, 234, 23, 23).tab(4),
            icon(id::REMOVE, "remove", tr(t::REMOVE)).at(344, 234, 23, 23).tab(5),
            icon(id::UP, "up", tr(t::UP)).at(371, 234, 23, 23).tab(6),
            icon(id::DOWN, "down", tr(t::DOWN)).at(398, 234, 23, 23).tab(7),
        ])])
    .finish(fonts)
}
