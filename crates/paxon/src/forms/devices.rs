//! The settings page of the devices. A button (not in Paxon 3) starts and stops the calibration
//! of a 6PACK or SRP TNC or a PR430. For a soundmodem it opens a menu with the test signals of
//! its mode, and stops the one that is sent. It is grey for the other devices. Another button lends
//! the port of a device to another Paxon and takes it back. "Check" says what is wrong with the
//! device selected (`forms::port_check`).
//!
//! All buttons stand in a row below the list: a device added and removed, what is done with the one
//! selected, and at the right end a device moved up and down (or dragged with the mouse). The
//! buttons with a text are as wide as their texts need, so that the row fits in every language.

use super::dsl::{B, anchor, button, ctl, group, window};
use i18n::Language;
use i18n::form::devices as t;
use widgets::form::Anchors;
use widgets::theme::caption_width;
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

/// The top and the height of the row of buttons, and what is between two of them.
const ROW: (i32, i32) = (248, 23);
const GAP: i32 = 5;
/// The left and right end of the list and of the row.
const ENDS: (i32, i32) = (6, 459);
/// What a button has beside its text at most, both sides together.
const ROOM: i32 = 24;

/// A button of the list with the picture `glyph`; `text` is its hint.
fn icon(name: &str, glyph: &str, text: String) -> B {
    let button = Button { glyph: Some(glyph.into()), ..Default::default() };
    ctl(name, Kind::Button(button)).with(|c| {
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
    // from the right end
    let at_end =
        |button: B, x: i32| button.at(x, ROW.0, ROW.1, ROW.1).anchors(anchor::RIGHT_BOTTOM);
    let down_x = ENDS.1 - ROW.1;
    let up_x = down_x - GAP - ROW.1;
    // from the left, one after the other
    let mut x = ENDS.0;
    let mut next = |button: B, w: i32| {
        let left = x;
        x += w + GAP;
        button.at(left, ROW.0, w, ROW.1).anchors(anchor::LEFT_BOTTOM)
    };
    let add = next(icon(id::ADD, "add", tr(t::ADD)), ROW.1);
    let remove = next(icon(id::REMOVE, "remove", tr(t::REMOVE)), ROW.1);
    // As wide as the text. Two change theirs (`DevicePage::update_buttons`): "Stop" while the
    // device calibrates or sends a test signal, there the longer one counts, so that nothing
    // moves; "Take back" while it is lent, that button is the last and grows. What long texts
    // leave is shared, twice the gap free before the arrows.
    let face = fonts.dialog(false);
    let text = |texts: &[i18n::Id]| {
        texts.iter().map(|t| caption_width(t.text_in(lang), &face)).max().unwrap_or(0)
    };
    let widths = [
        text(&[t::PROPERTIES]),
        text(&[t::CHECK]),
        text(&[t::CALIBRATE, t::CALIBRATE_STOP]),
        text(&[t::LEND, t::TAKE_BACK]),
    ];
    let left = ENDS.0 + 2 * (ROW.1 + GAP);
    let free = up_x - 2 * GAP - left - 3 * GAP - widths.iter().sum::<i32>();
    let room = (free / 4).min(ROOM);
    let [properties, check, calibrate, _] = widths.map(|w| w + room);
    let lend_widths =
        [t::LEND, t::TAKE_BACK].map(|t| (t.text_in(lang).to_string(), text(&[t]) + room));
    let properties = next(button(id::PROPERTIES, tr(t::PROPERTIES)), properties);
    let check = next(button(id::CHECK, tr(t::CHECK)), check);
    let calibrate = next(button(id::CALIBRATE, tr(t::CALIBRATE)), calibrate);
    let lend = next(button(id::LEND, tr(t::LEND)), lend_widths[0].1).with(move |c| {
        if let Kind::Button(b) = &mut c.kind {
            b.widths = lend_widths.into();
        }
    });
    let up = at_end(icon(id::UP, "up", tr(t::UP)), up_x);
    let down = at_end(icon(id::DOWN, "down", tr(t::DOWN)), down_x);
    window(
        id::FORM,
        // as large as its page in the settings
        477,
        291,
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
        .at(6, 6, 465, 279)
        .anchors(Anchors::ALL)
        .tab(0)
        .tab_stop(true)
        .children([
            add.tab(1),
            remove.tab(2),
            properties.tab(3),
            check.disabled().tab(4),
            calibrate.disabled().tab(5).with(move |c| {
                c.menus = vec![PopupMenu {
                    name: id::TEST_MENU.into(),
                    images: None,
                    items: items.into(),
                }];
            }),
            lend.disabled().tab(6),
            up.tab(7),
            down.tab(8),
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
            .at(ENDS.0, 19, ENDS.1 - ENDS.0, 224)
            .anchors(Anchors::ALL)
            .tab(0),
        ])])
    .finish(fonts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (That every text fits its button: `tests/texts.rs`.)
    #[test]
    fn the_buttons_stand_side_by_side_in_every_language() {
        for fonts in [Fonts::new(None, &[]), Fonts::new(None, &[]).with_selawik()] {
            for (lang, lend) in
                Language::ALL.into_iter().flat_map(|l| [(l, t::LEND), (l, t::TAKE_BACK)])
            {
                let mut form = build(lang, &fonts);
                form.find_mut(id::LEND).unwrap().set_caption(lend.text_in(lang));
                // the same room beside both of its texts as beside those of the others
                let room = |name| {
                    let c = form.find(name).unwrap();
                    c.rect.w - caption_width(c.caption(), &fonts.dialog(false))
                };
                assert_eq!(room(id::LEND), room(id::PROPERTIES), "{lang:?}");
                let row = [
                    id::ADD,
                    id::REMOVE,
                    id::PROPERTIES,
                    id::CHECK,
                    id::CALIBRATE,
                    id::LEND,
                    id::UP,
                    id::DOWN,
                ]
                .map(|name| form.find(name).unwrap().rect);
                for pair in row.windows(2) {
                    assert!(pair[0].right() + GAP <= pair[1].x, "{lang:?}: {row:?}");
                }
                let list = form.find(id::DEVICE_LIST).unwrap().rect;
                assert_eq!((row[0].x, row[7].right()), (list.x, list.right()));
                assert!(list.bottom() < row[0].y);
            }
        }
    }
}
