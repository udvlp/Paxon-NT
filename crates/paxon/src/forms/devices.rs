//! The settings page of the devices. The list has a context menu (not in Paxon 3) that
//! calibrates a 6PACK or SRP TNC or a PR430 and has the soundmodem send test signals; the page
//! shows its items for those devices only.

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
    pub const DEVICE_MENU: &str = "device_menu";
    pub const CALIBRATE: &str = "calibrate";
    pub const CALIBRATE_STOP: &str = "calibrate_stop";
    pub const TEST_MARK: &str = "test_mark";
    pub const TEST_SPACE: &str = "test_space";
    pub const TEST_ALTERNATING: &str = "test_alternating";
    pub const TEST_BIT_ERRORS: &str = "test_bit_errors";
    pub const TEST_STOP: &str = "test_stop";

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
        (id::CALIBRATE, t::CALIBRATE),
        (id::CALIBRATE_STOP, t::CALIBRATE_STOP),
        (id::TEST_MARK, t::TEST_MARK),
        (id::TEST_SPACE, t::TEST_SPACE),
        (id::TEST_ALTERNATING, t::TEST_ALTERNATING),
        (id::TEST_BIT_ERRORS, t::TEST_BIT_ERRORS),
        (id::TEST_STOP, t::TEST_STOP),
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
            // Dutch: "Eigenschappen" needs a wider button, the others move right
            button(id::PROPERTIES, tr(t::PROPERTIES))
                .at(6, 234, lang.pick(79, 79, 79, 79, 79, 79, 89), 23)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(1),
            button(id::ADD, tr(t::ADD))
                .at(lang.pick(90, 90, 90, 90, 90, 90, 100), 234, 79, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(2),
            button(id::REMOVE, tr(t::REMOVE))
                .at(lang.pick(174, 174, 174, 174, 174, 174, 184), 234, 79, 23)
                .anchors(anchor::LEFT_BOTTOM)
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
            .tab(0)
            .with(move |c| {
                c.popup_menu = Some(id::DEVICE_MENU.into());
                c.menus = vec![PopupMenu {
                    name: id::DEVICE_MENU.into(),
                    images: None,
                    items: items.into(),
                }];
            }),
            ctl(
                id::DOWN,
                Kind::Button(Button { glyph: Some("down".into()), ..Default::default() }),
            )
            .at(295, 234, 23, 23)
            .anchors(anchor::LEFT_BOTTOM)
            .tab(5),
            ctl(id::UP, Kind::Button(Button { glyph: Some("up".into()), ..Default::default() }))
                .at(268, 234, 23, 23)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(4),
        ])])
    .finish(fonts)
}
