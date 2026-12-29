//! View › Modem: how a modem that is an extension stands, in a window beside the main
//! window: its link, the levels in use, the spectrum and the points of the last frame (not in
//! Paxon 3).

use super::dsl::{B, check, combo, ctl, label, window};
use super::radio_view::LAMP_OFF;
use i18n::Language;
use i18n::form::modem_view as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "modem_view";
    pub const DEVICE_LABEL: &str = "device_label";
    pub const DEVICE: &str = "device";
    pub const STATE: &str = "state";
    pub const BUSY: &str = "busy";
    pub const BUSY_LABEL: &str = "busy_label";
    pub const TX: &str = "tx";
    pub const TX_LABEL: &str = "tx_label";
    pub const SPECTRUM: &str = "spectrum";
    pub const POINTS: &str = "points";
    pub const LEVEL_SENT_LABEL: &str = "level_sent_label";
    pub const LEVEL_SENT: &str = "level_sent";
    pub const LEVEL_HEARD_LABEL: &str = "level_heard_label";
    pub const LEVEL_HEARD: &str = "level_heard";
    pub const SNR_LABEL: &str = "snr_label";
    pub const SNR: &str = "snr";
    pub const OFFSET_LABEL: &str = "offset_label";
    pub const OFFSET: &str = "offset";
    pub const INPUT_LABEL: &str = "input_label";
    pub const INPUT: &str = "input";
    pub const BYTES_SENT_LABEL: &str = "bytes_sent_label";
    pub const BYTES_SENT: &str = "bytes_sent";
    pub const BYTES_HEARD_LABEL: &str = "bytes_heard_label";
    pub const BYTES_HEARD: &str = "bytes_heard";
    pub const WAITING_LABEL: &str = "waiting_label";
    pub const WAITING: &str = "waiting";
    pub const DURATION_LABEL: &str = "duration_label";
    pub const DURATION: &str = "duration";
    pub const FRAMES_LABEL: &str = "frames_label";
    pub const FRAMES: &str = "frames";
    pub const ON_TOP: &str = "on_top";
}

/// The least width of the window.
pub const MIN_WIDTH: i32 = 556;
/// The ink of the two pictures.
const INK: Rgb = Rgb::hex(0x2F6FD0);

/// The form with the texts of `lang`, laid out, its pictures empty.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let top = Anchors { left: true, top: true, right: true, bottom: false };
    let top_right = Anchors { left: false, top: true, right: true, bottom: false };
    let bottom = Anchors { left: true, top: false, right: false, bottom: true };
    let right_side = Anchors { left: false, top: true, right: true, bottom: true };
    let lamp = |name: &str| -> B {
        ctl(name, Kind::Shape(Shape { fill: Some(LAMP_OFF), pen: color::GRAY_TEXT, pen_width: 1 }))
    };
    let plot = |name: &str, caption: i18n::Id, shape: PlotShape, lines: Vec<f32>| {
        let ticks = Vec::new();
        ctl(name, Kind::Plot(Plot { caption: tr(caption), color: INK, shape, ticks, lines }))
    };
    let rows = [
        [
            (id::LEVEL_SENT_LABEL, t::LEVEL_SENT, id::LEVEL_SENT),
            (id::BYTES_SENT_LABEL, t::BYTES_SENT, id::BYTES_SENT),
        ],
        [
            (id::LEVEL_HEARD_LABEL, t::LEVEL_HEARD, id::LEVEL_HEARD),
            (id::BYTES_HEARD_LABEL, t::BYTES_HEARD, id::BYTES_HEARD),
        ],
        [(id::SNR_LABEL, t::SNR, id::SNR), (id::WAITING_LABEL, t::WAITING_BYTES, id::WAITING)],
        [
            (id::OFFSET_LABEL, t::OFFSET, id::OFFSET),
            (id::DURATION_LABEL, t::DURATION, id::DURATION),
        ],
        [(id::INPUT_LABEL, t::INPUT, id::INPUT), (id::FRAMES_LABEL, t::FRAMES, id::FRAMES)],
    ];
    let rows = rows.into_iter().enumerate().flat_map(|(row, columns)| {
        let y = 244 + 20 * row as i32;
        let column = |(i, (name, text, value)): (usize, (&str, i18n::Id, &str))| {
            let (x, width) = [(8, 112), (258, 140)][i];
            [
                label(name, tr(text)).at(x, y, 132, 16).anchors(bottom),
                label(value, String::new()).no_accel().at(x + 134, y, width, 16).anchors(bottom),
            ]
        };
        columns.into_iter().enumerate().flat_map(column).collect::<Vec<_>>()
    });
    window(
        id::FORM,
        540,
        380,
        Window {
            caption: tr(t::TITLE),
            border: Border::ResizableToolWindow,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            outer_size: Some((MIN_WIDTH, 419)),
            min_width: MIN_WIDTH,
            min_height: 419,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        label(id::DEVICE_LABEL, tr(t::DEVICE_LABEL)).focus(id::DEVICE).at(8, 10, 80, 13),
        combo(id::DEVICE, ComboStyle::DropDownList).at(93, 8, 439, 21).anchors(top).tab(0),
        label(id::STATE, String::new()).bold().no_accel().at(8, 40, 344, 16).anchors(top),
        lamp(id::BUSY).at(364, 42, 12, 12).anchors(top_right),
        label(id::BUSY_LABEL, tr(t::HEARS)).at(382, 40, 62, 16).anchors(top_right),
        lamp(id::TX).at(452, 42, 12, 12).anchors(top_right),
        label(id::TX_LABEL, tr(t::SENDS)).at(470, 40, 62, 16).anchors(top_right),
        plot(id::SPECTRUM, t::SPECTRUM, PlotShape::Curve(Vec::new()), vec![1.0 / 3.0, 2.0 / 3.0])
            .at(8, 64, 358, 170)
            .anchors(Anchors::ALL),
        plot(id::POINTS, t::POINTS, PlotShape::Points(Vec::new()), vec![0.5])
            .with(|c| {
                if let Kind::Plot(p) = &mut c.kind {
                    p.ticks = vec![(0.5, String::new())];
                }
            })
            .at(374, 64, 158, 170)
            .anchors(right_side),
    ])
    .children(rows)
    .children([check(id::ON_TOP, tr(t::ON_TOP)).at(8, 353, 524, 17).anchors(bottom).tab(1)])
    .finish(fonts)
}
