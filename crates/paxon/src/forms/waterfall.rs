//! View › Waterfall: the spectrum of what a soundmodem records over time, in a window beside
//! the main window (not in Paxon 3).

use super::dsl::{check, combo, ctl, label, window};
use i18n::Language;
use i18n::form::waterfall as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, color};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "waterfall";
    pub const DEVICE_LABEL: &str = "device_label";
    pub const DEVICE: &str = "device";
    pub const PICTURE: &str = "picture";
    pub const ON_TOP: &str = "on_top";
}

/// The least width of the window.
pub const MIN_WIDTH: i32 = 376;

/// The form with the texts of `lang`, laid out, its picture empty.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let top = Anchors { left: true, top: true, right: true, bottom: false };
    let bottom = Anchors { left: true, top: false, right: false, bottom: true };
    let picture = Plot {
        caption: String::new(),
        color: color::WINDOW_TEXT,
        shape: PlotShape::Rows {
            width: 1,
            values: Vec::new(),
            next: 0,
            at: 0.0,
            marks: Vec::new(),
        },
        ticks: Vec::new(),
        lines: Vec::new(),
    };
    window(
        id::FORM,
        540,
        340,
        Window {
            caption: tr(t::TITLE),
            border: Border::ResizableToolWindow,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            outer_size: Some((556, 379)),
            min_width: MIN_WIDTH,
            min_height: 240,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        label(id::DEVICE_LABEL, tr(t::DEVICE_LABEL)).focus(id::DEVICE).at(8, 10, 110, 13),
        combo(id::DEVICE, ComboStyle::DropDownList).at(123, 8, 409, 21).anchors(top).tab(0),
        ctl(id::PICTURE, Kind::Plot(picture)).at(8, 40, 524, 264).anchors(Anchors::ALL),
        check(id::ON_TOP, tr(t::ON_TOP)).at(8, 313, 344, 17).anchors(bottom).tab(1),
    ])
    .finish(fonts)
}
