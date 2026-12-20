//! The window that shows how the link of the active channel works (not in Paxon 3): the
//! throughput, the frames not yet acknowledged, T1 and the round trip time, the frames sent
//! again, over the last minutes, and the counters of the link. It follows the active channel.

use super::dsl::{ctl, label, window};
use i18n::Language;
use i18n::form::link_inspector as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "link_inspector";
    pub const PATH: &str = "path";
    pub const STATE: &str = "state";
    pub const THROUGHPUT: &str = "throughput";
    pub const FRAMES: &str = "frames";
    pub const TIMES: &str = "times";
    pub const REPEATS: &str = "repeats";
    pub const FRAME_COUNTS: &str = "frame_counts";
    pub const BYTE_COUNTS: &str = "byte_counts";
}

/// Samples (one a second) a chart shows: five minutes.
pub const SPAN: usize = 300;

/// The colours of the series.
pub const RECEIVED: Rgb = Rgb::hex(0x2E9E4F);
pub const SENT: Rgb = Rgb::hex(0x2F6FD0);
pub const LIMIT: Rgb = Rgb::hex(0xA0A0A0);
pub const T1: Rgb = Rgb::hex(0xD9822B);
pub const SRTT: Rgb = Rgb::hex(0x2E9E4F);
pub const RESENT: Rgb = Rgb::hex(0xD03030);

/// The form with the texts of `lang`, laid out, its charts without values.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let series = |name: i18n::Id, color: Rgb, filled: bool| Series {
        name: tr(name),
        color,
        values: Vec::new(),
        filled,
    };
    let chart = |name: &str, caption: i18n::Id, series: Vec<Series>, min_top: f64, unit: &str| {
        ctl(
            name,
            Kind::Chart(Chart {
                caption: tr(caption),
                series,
                span: SPAN,
                min_top,
                unit: unit.into(),
            }),
        )
    };
    window(
        id::FORM,
        420,
        354,
        Window {
            caption: tr(t::TITLE),
            border: Border::ToolWindow,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnMain,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        label(id::PATH, tr(t::NO_LINK)).at(8, 6, 404, 13).bold().no_accel(),
        label(id::STATE, String::new()).at(8, 22, 404, 13).no_accel(),
        chart(
            id::THROUGHPUT,
            t::THROUGHPUT,
            vec![series(t::RECEIVED, RECEIVED, true), series(t::SENT, SENT, false)],
            100.0,
            "B/s",
        )
        .at(8, 42, 404, 64),
        chart(
            id::FRAMES,
            t::FRAMES,
            vec![series(t::MAX_FRAME, LIMIT, false), series(t::UNACKED, SENT, true)],
            2.0,
            "",
        )
        .at(8, 110, 404, 64),
        chart(
            id::TIMES,
            t::TIMES,
            vec![series(t::T1, T1, false), series(t::SRTT, SRTT, false)],
            1.0,
            "s",
        )
        .at(8, 178, 404, 64),
        chart(
            id::REPEATS,
            t::REPEATS,
            vec![series(t::RESENT, RESENT, true), series(t::TRIES, T1, false)],
            2.0,
            "",
        )
        .at(8, 246, 404, 64),
        label(id::FRAME_COUNTS, String::new()).at(8, 316, 404, 13).no_accel(),
        label(id::BYTE_COUNTS, String::new()).at(8, 332, 404, 13).no_accel(),
    ])
    .finish(fonts)
}
