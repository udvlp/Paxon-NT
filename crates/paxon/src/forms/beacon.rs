//! Connection › Beacon: a text or an APRS position report sent as UI frame, once or again and
//! again (not in Paxon 3).

use super::dsl::{cancel, check, combo, ctl, edit, label, radio, window};
use i18n::Language;
use i18n::form::beacon as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "beacon";
    pub const CHANNEL_LABEL: &str = "channel_label";
    pub const CHANNEL: &str = "channel";
    pub const MY_CALL_LABEL: &str = "my_call_label";
    pub const MY_CALL: &str = "my_call";
    pub const DESTINATION_LABEL: &str = "destination_label";
    pub const DESTINATION: &str = "destination";
    pub const TEXT_MODE: &str = "text_mode";
    pub const APRS_MODE: &str = "aprs_mode";
    pub const PAGES: &str = "pages";
    pub const TEXT_PAGE: &str = "text_page";
    pub const APRS_PAGE: &str = "aprs_page";
    pub const TEXT: &str = "text";
    pub const LENGTH: &str = "length";
    pub const PLACE_LABEL: &str = "place_label";
    pub const PLACE: &str = "place";
    pub const SYMBOL_LABEL: &str = "symbol_label";
    pub const SYMBOL: &str = "symbol";
    pub const COMMENT_LABEL: &str = "comment_label";
    pub const COMMENT: &str = "comment";
    pub const COMMENT_LENGTH: &str = "comment_length";
    pub const PREVIEW: &str = "preview";
    pub const REPEAT: &str = "repeat";
    pub const MINUTES: &str = "minutes";
    pub const MINUTES_UPDOWN: &str = "minutes_updown";
    pub const MINUTES_LABEL: &str = "minutes_label";
    pub const TEXT_HINT: &str = "text_hint";
    pub const RESTART: &str = "restart";
    pub const SEND: &str = "send";
    pub const CANCEL: &str = "cancel";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let calls = |id: &str| {
        ctl(
            id,
            Kind::ComboBox(Box::new(ComboBox {
                drop_count: 10,
                char_case: CharCase::Upper,
                max_length: 80,
                ..Default::default()
            })),
        )
    };
    let page =
        |id: &str| ctl(id, Kind::TabPage(TabPage { tab_visible: false, ..Default::default() }));
    let length = |id: &str| {
        label(id, String::new()).transparent().no_accel().text_align(HAlign::Right, VAlign::Top)
    };
    window(
        id::FORM,
        330,
        361,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        label(id::CHANNEL_LABEL, tr(t::CHANNEL_LABEL))
            .transparent()
            .focus(id::CHANNEL)
            .at(8, 8, 314, 13),
        combo(id::CHANNEL, ComboStyle::DropDownList).at(8, 27, 314, 21).tab(0),
        label(id::MY_CALL_LABEL, tr(t::MY_CALL_LABEL))
            .transparent()
            .focus(id::MY_CALL)
            .at(8, 56, 114, 13),
        calls(id::MY_CALL).at(8, 75, 110, 21).tab(1),
        label(id::DESTINATION_LABEL, tr(t::DESTINATION_LABEL))
            .transparent()
            .focus(id::DESTINATION)
            .at(126, 56, 196, 13),
        calls(id::DESTINATION).at(126, 75, 196, 21).tab(2),
        radio(id::TEXT_MODE, tr(t::TEXT_MODE)).at(8, 104, 146, 17).checked().tab(3),
        radio(id::APRS_MODE, tr(t::APRS_MODE)).at(162, 104, 160, 17).tab(4),
        ctl(
            id::PAGES,
            Kind::Tabs(Tabs {
                active_page: id::TEXT_PAGE.into(),
                tab_height: 6,
                tab_width: 6,
                hidden: true,
                ..Default::default()
            }),
        )
        .at(4, 121, 322, 147)
        .tab(5)
        .no_tab_stop()
        .children([
            page(id::TEXT_PAGE).children([
                length(id::LENGTH).at(0, 0, 314, 13),
                ctl(
                    id::TEXT,
                    Kind::Edit(Edit {
                        multiline: true,
                        want_returns: true,
                        scroll_bars: ScrollBars::Vertical,
                        ..Default::default()
                    }),
                )
                .at(0, 19, 314, 61)
                .tab(0),
                label(id::TEXT_HINT, tr(t::TEXT_HINT))
                    .transparent()
                    .no_accel()
                    .wrap()
                    .at(0, 88, 314, 49),
            ]),
            page(id::APRS_PAGE).children([
                label(id::PLACE_LABEL, tr(t::PLACE_LABEL))
                    .transparent()
                    .focus(id::PLACE)
                    .at(0, 0, 170, 13),
                edit(id::PLACE).at(0, 19, 170, 21).tab(0),
                label(id::SYMBOL_LABEL, tr(t::SYMBOL_LABEL))
                    .transparent()
                    .focus(id::SYMBOL)
                    .at(178, 0, 136, 13),
                combo(id::SYMBOL, ComboStyle::DropDown).at(178, 19, 136, 21).tab(1),
                label(id::COMMENT_LABEL, tr(t::COMMENT_LABEL))
                    .transparent()
                    .focus(id::COMMENT)
                    .at(0, 48, 150, 13),
                length(id::COMMENT_LENGTH).at(154, 48, 160, 13),
                edit(id::COMMENT).at(0, 67, 314, 21).tab(2),
                label(id::PREVIEW, tr(t::PLACE_HINT))
                    .transparent()
                    .no_accel()
                    .wrap()
                    .at(0, 96, 314, 41),
            ]),
        ]),
        check(id::REPEAT, tr(t::REPEAT)).at(8, 274, 156, 17).tab(6),
        ctl(
            id::MINUTES,
            Kind::Edit(Edit {
                text: "10".into(),
                word_wrap: false,
                max_length: 4,
                numbers_only: true,
                align: HAlign::Right,
                exit_events: true,
                ..Default::default()
            }),
        )
        .at(170, 272, 41, 21)
        .tab(7),
        ctl(
            id::MINUTES_UPDOWN,
            Kind::UpDown(UpDown {
                buddy: Some(id::MINUTES.into()),
                min: paxcore::BEACON_MIN_MINUTES.into(),
                max: paxcore::BEACON_MAX_MINUTES.into(),
                position: 10,
                increment: 1,
                thousands: false,
            }),
        )
        .at(211, 272, 13, 21)
        .tab(8),
        label(id::MINUTES_LABEL, tr(t::MINUTES_LABEL)).transparent().at(231, 275, 91, 13),
        check(id::RESTART, tr(t::RESTART)).at(8, 301, 314, 17).tab(9),
        ctl(
            id::SEND,
            Kind::Button(Button { caption: tr(t::SEND), default: true, ..Default::default() }),
        )
        .at(155, 330, 81, 23)
        .tab(10),
        cancel(id::CANCEL, tr(t::CANCEL)).at(241, 330, 81, 23).tab(11),
    ])
    .finish(fonts)
}
