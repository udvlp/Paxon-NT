//! The settings page of the devices. A button (not in Paxon 3) starts and stops the calibration
//! of a 6PACK or SRP TNC or a PR430. For a soundmodem it opens a menu with the test signals of
//! its mode, and stops the one that is sent. It is grey for the other devices.

use super::dsl::{anchor, button, ctl, group, window};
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
            // (`DevicePage::update_calibrate`)
            button(id::CALIBRATE, tr(t::CALIBRATE))
                .at(107, 234, 79, 23)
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
            button(id::ADD, tr(t::ADD)).at(191, 234, 79, 23).anchors(anchor::LEFT_BOTTOM).tab(3),
            button(id::REMOVE, tr(t::REMOVE))
                .at(275, 234, 79, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(4),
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
            ctl(
                id::DOWN,
                Kind::Button(Button { glyph: Some("down".into()), ..Default::default() }),
            )
            .at(398, 234, 23, 23)
            .anchors(anchor::LEFT_BOTTOM)
            .tab(6),
            ctl(id::UP, Kind::Button(Button { glyph: Some("up".into()), ..Default::default() }))
                .at(371, 234, 23, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(5),
        ])])
    .finish(fonts)
}
