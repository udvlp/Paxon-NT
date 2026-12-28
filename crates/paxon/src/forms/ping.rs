//! Tools › Ping: TEST frames to a station and what comes back (not in Paxon 3).

use super::dsl::{cancel, combo, ctl, label, window};
use i18n::Language;
use i18n::form::ping as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "ping";
    pub const CALL_LABEL: &str = "call_label";
    pub const CALL: &str = "call";
    pub const CHANNEL_LABEL: &str = "channel_label";
    pub const CHANNEL: &str = "channel";
    pub const MY_CALL_LABEL: &str = "my_call_label";
    pub const MY_CALL: &str = "my_call";
    pub const RESULTS: &str = "results";
    pub const SUMMARY: &str = "summary";
    pub const START: &str = "start";
    pub const CLOSE: &str = "close";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let call = |name: &str| {
        ctl(
            name,
            Kind::ComboBox(Box::new(ComboBox {
                drop_count: 10,
                char_case: CharCase::Upper,
                // (a path, as in the connect dialog)
                max_length: 250,
                ..Default::default()
            })),
        )
        .font("Fixedsys", -12)
    };
    window(
        id::FORM,
        360,
        356,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            active_control: Some(id::CALL.into()),
            ..Default::default()
        },
    )
    .children([
        label(id::CALL_LABEL, tr(t::CALL_LABEL)).at(8, 8, 344, 16).focus(id::CALL),
        call(id::CALL).at(8, 27, 344, 23).tab(0),
        label(id::MY_CALL_LABEL, tr(t::MY_CALL_LABEL)).at(8, 58, 130, 16).focus(id::MY_CALL),
        call(id::MY_CALL).at(8, 77, 130, 23).tab(1),
        label(id::CHANNEL_LABEL, tr(t::CHANNEL_LABEL)).at(146, 58, 206, 16).focus(id::CHANNEL),
        combo(id::CHANNEL, ComboStyle::DropDownList).at(146, 77, 206, 23).tab(2),
        ctl(
            id::RESULTS,
            Kind::ListView(ListView {
                columns: vec![
                    Column { caption: tr(t::COLUMN_1), width: 90, ..Default::default() },
                    Column {
                        caption: tr(t::COLUMN_2),
                        width: 200,
                        auto_size: true,
                        ..Default::default()
                    },
                ],
                row_select: true,
                read_only: true,
                column_click: false,
                ..Default::default()
            }),
        )
        .at(8, 110, 344, 142)
        .tab(3),
        label(id::SUMMARY, String::new()).wrap().at(8, 260, 344, 50),
        ctl(
            id::START,
            Kind::Button(Button { caption: tr(t::START), default: true, ..Default::default() }),
        )
        .at(170, 325, 87, 23)
        .tab(4),
        cancel(id::CLOSE, tr(t::CLOSE)).at(265, 325, 87, 23).tab(5),
    ])
    .finish(fonts)
}
