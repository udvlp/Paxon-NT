//! Connection › Beacon: a text sent as UI frame, once or again and again (not in Paxon 3).

use super::dsl::{button, cancel, check, combo, ctl, label, window};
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
    pub const TEXT_LABEL: &str = "text_label";
    pub const TEXT: &str = "text";
    pub const LENGTH: &str = "length";
    pub const REPEAT: &str = "repeat";
    pub const MINUTES: &str = "minutes";
    pub const MINUTES_UPDOWN: &str = "minutes_updown";
    pub const MINUTES_LABEL: &str = "minutes_label";
    pub const STATE: &str = "state";
    pub const SEND: &str = "send";
    pub const END: &str = "end";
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
    window(
        id::FORM,
        330,
        318,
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
        label(id::TEXT_LABEL, tr(t::TEXT_LABEL)).transparent().focus(id::TEXT).at(8, 104, 150, 13),
        label(id::LENGTH, String::new())
            .transparent()
            .no_accel()
            .text_align(HAlign::Right, VAlign::Top)
            .at(162, 104, 160, 13),
        ctl(
            id::TEXT,
            Kind::Edit(Edit {
                multiline: true,
                want_returns: true,
                scroll_bars: ScrollBars::Vertical,
                ..Default::default()
            }),
        )
        .at(8, 123, 314, 82)
        .tab(3),
        check(id::REPEAT, tr(t::REPEAT)).at(8, 215, 156, 17).tab(4),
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
        .at(170, 213, 41, 21)
        .tab(5),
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
        .at(211, 213, 13, 21)
        .tab(6),
        label(id::MINUTES_LABEL, tr(t::MINUTES_LABEL)).transparent().at(231, 217, 91, 13),
        label(id::STATE, tr(t::STATE)).transparent().no_accel().wrap().at(8, 244, 314, 32),
        ctl(
            id::SEND,
            Kind::Button(Button { caption: tr(t::SEND), default: true, ..Default::default() }),
        )
        .at(69, 287, 81, 23)
        .tab(7),
        button(id::END, tr(t::END)).at(155, 287, 81, 23).disabled().tab(8),
        cancel(id::CANCEL, tr(t::CANCEL)).at(241, 287, 81, 23).tab(9),
    ])
    .finish(fonts)
}
