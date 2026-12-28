//! Settings › Devices › Check: what the core can tell of the port of a device, and what to do
//! about it; a ping to a station, once asked for (not in Paxon 3).

use super::dsl::{button, cancel, ctl, label, window};
use i18n::Language;
use i18n::form::port_check as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "port_check";
    pub const DEVICE: &str = "device";
    pub const POINTS: &str = "points";
    pub const ADVICE: &str = "advice";
    pub const CALL_LABEL: &str = "call_label";
    pub const CALL: &str = "call";
    pub const PING: &str = "ping";
    pub const PING_STATE: &str = "ping_state";
    pub const CLOSE: &str = "close";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let column = |caption, width| Column { caption: tr(caption), width, ..Default::default() };
    window(
        id::FORM,
        440,
        371,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            active_control: Some(id::POINTS.into()),
            ..Default::default()
        },
    )
    .children([
        // the device as the list of the page names it
        label(id::DEVICE, String::new()).no_accel().at(8, 8, 424, 16),
        ctl(
            id::POINTS,
            Kind::ListView(ListView {
                columns: vec![
                    column(t::COLUMN_1, 100),
                    column(t::COLUMN_2, 90),
                    Column { auto_size: true, ..column(t::COLUMN_3, 210) },
                ],
                row_select: true,
                read_only: true,
                column_click: false,
                ..Default::default()
            }),
        )
        .at(8, 27, 424, 160)
        .tab(0),
        label(id::ADVICE, String::new()).no_accel().wrap().at(8, 195, 424, 48),
        label(id::CALL_LABEL, tr(t::CALL_LABEL)).at(8, 251, 290, 16).focus(id::CALL),
        ctl(
            id::CALL,
            Kind::ComboBox(Box::new(ComboBox {
                drop_count: 10,
                char_case: CharCase::Upper,
                // (a path, as in the connect dialog)
                max_length: 250,
                ..Default::default()
            })),
        )
        .font("Fixedsys", -12)
        .at(8, 270, 290, 23)
        .tab(1),
        button(id::PING, tr(t::PING)).at(306, 269, 126, 25).tab(2),
        label(id::PING_STATE, tr(t::PING_HINT)).no_accel().wrap().at(8, 299, 424, 32),
        cancel(id::CLOSE, tr(t::CLOSE)).at(345, 340, 87, 23).tab(3),
    ])
    .finish(fonts)
}
