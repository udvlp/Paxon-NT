//! View › Transceiver: what a transceiver that the settings tune (PR430, UV-K5) is on, set in a
//! window beside the main window, and the memories it is tuned to (not in Paxon 3).

use super::dsl::{B, button, check, combo, ctl, edit, label, panel, window};
use i18n::Language;
use i18n::form::radio_view as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "radio_view";
    pub const DEVICE_LABEL: &str = "device_label";
    pub const DEVICE: &str = "device";
    pub const DISPLAY: &str = "display";
    pub const SHOWN_FREQUENCY: &str = "shown_frequency";
    pub const SHOWN_SHIFT: &str = "shown_shift";
    pub const SHOWN_MODE: &str = "shown_mode";
    pub const SHOWN_POWER: &str = "shown_power";
    pub const S_METER_LABEL: &str = "s_meter_label";
    pub const S_METER: &str = "s_meter";
    pub const DCD: &str = "dcd";
    pub const DCD_LABEL: &str = "dcd_label";
    pub const TX: &str = "tx";
    pub const TX_LABEL: &str = "tx_label";
    pub const STATE: &str = "state";
    pub const FREQUENCY_LABEL: &str = "frequency_label";
    pub const FREQUENCY: &str = "frequency";
    pub const SHIFT_LABEL: &str = "shift_label";
    pub const SHIFT: &str = "shift";
    pub const MODE_LABEL: &str = "mode_label";
    pub const MODE: &str = "mode";
    pub const POWER_LABEL: &str = "power_label";
    pub const POWER: &str = "power";
    pub const MEMORIES_LABEL: &str = "memories_label";
    pub const MEMORIES: &str = "memories";
    pub const SET: &str = "set";
    pub const CONNECT: &str = "connect";
    pub const STORE: &str = "store";
    pub const EDIT: &str = "edit";
    pub const DELETE: &str = "delete";
    pub const ON_TOP: &str = "on_top";
}

/// The strongest signal on the gauge.
pub const S_METER_MAX: i64 = 63;
/// The least width of the window.
pub const MIN_WIDTH: i32 = 452;
/// The gauge and the lamps: off, a signal, sending.
pub const LAMP_OFF: Rgb = Rgb::new(200, 200, 200);
pub const SIGNAL_COLOR: Rgb = Rgb::new(64, 160, 64);
pub const TX_COLOR: Rgb = Rgb::new(208, 48, 48);

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let top = Anchors { left: true, top: true, right: true, bottom: false };
    let top_right = Anchors { left: false, top: true, right: true, bottom: false };
    let bottom = Anchors { left: true, top: false, right: false, bottom: true };
    let column =
        |caption: i18n::Id, width| Column { caption: tr(caption), width, ..Default::default() };
    let label_for = |name: &str, text: i18n::Id, focus: &str| label(name, tr(text)).focus(focus);
    let value = |name: &str| label(name, String::new()).no_accel().transparent();
    let lamp = |name: &str| -> B {
        ctl(name, Kind::Shape(Shape { fill: Some(LAMP_OFF), pen: color::GRAY_TEXT, pen_width: 1 }))
    };
    window(
        id::FORM,
        436,
        464,
        Window {
            caption: tr(t::TITLE),
            border: Border::ResizableToolWindow,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            outer_size: Some((452, 503)),
            min_width: MIN_WIDTH,
            min_height: 420,
            key_preview: true,
            active_control: Some(id::MEMORIES.into()),
            ..Default::default()
        },
    )
    .children([
        label_for(id::DEVICE_LABEL, t::DEVICE_LABEL, id::DEVICE).at(8, 10, 80, 13),
        combo(id::DEVICE, ComboStyle::DropDownList).at(93, 8, 335, 21).anchors(top).tab(0),
        panel(id::DISPLAY, Edge::Sunken)
            .color(color::WINDOW)
            .with(|c| {
                if let Kind::Panel(p) = &mut c.kind {
                    p.inherit_background = false;
                }
            })
            .at(8, 38, 420, 106)
            .anchors(top)
            .children([
                value(id::SHOWN_FREQUENCY).font("Segoe UI", -37).at(10, 6, 280, 48),
                value(id::SHOWN_SHIFT)
                    .text_align(HAlign::Right, VAlign::Top)
                    .at(300, 6, 110, 16)
                    .anchors(top_right),
                value(id::SHOWN_MODE)
                    .text_align(HAlign::Right, VAlign::Top)
                    .at(300, 24, 110, 16)
                    .anchors(top_right),
                value(id::SHOWN_POWER)
                    .text_align(HAlign::Right, VAlign::Top)
                    .at(300, 42, 110, 16)
                    .anchors(top_right),
                label(id::S_METER_LABEL, "S".into()).transparent().at(12, 61, 12, 16),
                ctl(
                    id::S_METER,
                    Kind::Gauge(Gauge {
                        min: 0,
                        max: S_METER_MAX,
                        progress: 0,
                        fore: SIGNAL_COLOR,
                        back: color::WINDOW,
                        border: true,
                        show_text: false,
                    }),
                )
                .at(30, 62, 260, 14)
                .anchors(top),
                lamp(id::DCD).at(308, 63, 12, 12).anchors(top_right),
                label(id::DCD_LABEL, "DCD".into())
                    .transparent()
                    .at(326, 61, 32, 16)
                    .anchors(top_right),
                lamp(id::TX).at(366, 63, 12, 12).anchors(top_right),
                label(id::TX_LABEL, "TX".into())
                    .transparent()
                    .at(384, 61, 26, 16)
                    .anchors(top_right),
                value(id::STATE).at(12, 84, 398, 16).anchors(top),
            ]),
        label_for(id::FREQUENCY_LABEL, t::FREQUENCY_LABEL, id::FREQUENCY).at(8, 154, 104, 13),
        edit(id::FREQUENCY).at(8, 173, 100, 21).tab(1),
        label_for(id::SHIFT_LABEL, t::SHIFT_LABEL, id::SHIFT).at(118, 154, 94, 13),
        combo(id::SHIFT, ComboStyle::DropDownList).at(118, 173, 90, 21).tab(2),
        label_for(id::MODE_LABEL, t::MODE_LABEL, id::MODE).at(218, 154, 96, 13),
        combo(id::MODE, ComboStyle::DropDownList).at(218, 173, 94, 21).tab(3),
        label_for(id::POWER_LABEL, t::POWER_LABEL, id::POWER).at(322, 154, 106, 13),
        combo(id::POWER, ComboStyle::DropDownList).at(322, 173, 106, 21).tab(4),
        label_for(id::MEMORIES_LABEL, t::MEMORIES_LABEL, id::MEMORIES).at(8, 206, 420, 13),
        ctl(
            id::MEMORIES,
            Kind::ListView(ListView {
                columns: vec![
                    column(t::COLUMN_NAME, 104),
                    column(t::COLUMN_FREQUENCY, 74),
                    column(t::COLUMN_SHIFT, 64),
                    column(t::COLUMN_MODE, 76),
                    column(t::COLUMN_STATION, 78),
                ],
                row_select: true,
                read_only: true,
                hide_selection: false,
                ..Default::default()
            }),
        )
        .at(8, 225, 420, 172)
        .anchors(Anchors::ALL)
        .tab(5),
        button(id::SET, tr(t::SET)).at(8, 406, 80, 23).anchors(bottom).disabled().tab(6),
        button(id::CONNECT, tr(t::CONNECT)).at(93, 406, 80, 23).anchors(bottom).disabled().tab(7),
        button(id::STORE, tr(t::STORE)).at(178, 406, 80, 23).anchors(bottom).tab(8),
        button(id::EDIT, tr(t::EDIT)).at(263, 406, 80, 23).anchors(bottom).disabled().tab(9),
        button(id::DELETE, tr(t::DELETE)).at(348, 406, 80, 23).anchors(bottom).disabled().tab(10),
        check(id::ON_TOP, tr(t::ON_TOP)).at(8, 438, 420, 17).anchors(bottom).tab(11),
    ])
    .finish(fonts)
}
