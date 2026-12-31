//! Pictures of values: charts over time and plots, their data and their drawing.

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::Face;

/// Values over time (not in Paxon 3): each series a step line, or filled, over the same
/// samples, the newest at the right; the scale from 0 to a round number above the largest
/// value shown, written top right with `unit`. The caption is written top left, the names
/// of the series after it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chart {
    pub caption: String,
    pub series: Vec<Series>,
    /// Samples the width stands for; older ones are not drawn.
    pub span: usize,
    /// The least top of the scale (small values do not fill the height).
    pub min_top: f64,
    /// Written after the top of the scale ("B/s").
    pub unit: String,
}

/// A series of a [`Chart`]: its values, oldest first.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    /// Written after the caption with a square in its colour.
    pub name: String,
    pub color: Rgb,
    pub values: Vec<f64>,
    /// Filled down to 0 instead of a line.
    pub filled: bool,
}

/// A picture of values (not in Paxon 3): a curve filled down to the bottom, points on a
/// square, or lines of colours. The caption is written top left; an empty one takes no room.
#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    pub caption: String,
    pub color: Rgb,
    pub shape: PlotShape,
    /// Upright grid lines: where, as a part of the width, and what is written below.
    pub ticks: Vec<(f32, String)>,
    /// Level grid lines: where, as a part of the height.
    pub lines: Vec<f32>,
}

/// What a [`Plot`] shows.
#[derive(Debug, Clone, PartialEq)]
pub enum PlotShape {
    /// From the left to the right edge, as parts of the height.
    Curve(Vec<f32>),
    /// To the right and up from the middle, each from -1 to 1.
    Points(Vec<[f32; 2]>),
    /// Rows of `width` values each, one after the other, the oldest first: the newest is drawn
    /// at the top, a pixel high, from dark (0) to bright (255). The upright lines at `marks`,
    /// parts of the width, lie over them. The rows are counted, `next` is the number after the
    /// last one; at the top edge is the place `at` in this count, so that a picture can move by
    /// less than a row (at a display scale; those after it are not seen yet).
    Rows { width: usize, values: Vec<u8>, next: u64, at: f64, marks: Vec<f32> },
}

/// The top of a chart's scale: the least round number (1, 2 or 5 times a power of ten) not
/// below `v`.
pub fn chart_top(v: f64) -> f64 {
    if !v.is_finite() || v <= 0.0 {
        return 1.0;
    }
    let mut p = 1.0;
    while p * 10.0 <= v {
        p *= 10.0;
    }
    while p > v {
        p /= 10.0;
    }
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p).find(|&t| t >= v).unwrap_or(10.0 * p)
}

/// A chart (`widget::Chart`): a sunken frame in the window colour, the caption top left, the
/// top of the scale top right, a grid line at half the height, and the series as step lines
/// or filled columns, the newest sample at the right edge.
pub fn chart(bmp: &mut Bitmap, r: Rect, c: &Chart, face: &Face) {
    bmp.fill_rect(r, color::WINDOW);
    bmp.frame2(r, color::BTN_SHADOW, color::BTN_HIGHLIGHT);
    let inner = r.inflate(-1, -1);
    let th = face.height() + 2;
    let plot = Rect::new(inner.x + 1, inner.y + th, inner.w - 2, inner.h - th - 1);
    if plot.w <= 0 || plot.h <= 1 {
        return;
    }
    let span = c.span.max(1);
    let shown = |s: &Series| s.values[s.values.len().saturating_sub(span)..].to_vec();
    let largest = c.series.iter().flat_map(shown).fold(0.0f64, f64::max);
    let top = chart_top(largest.max(c.min_top));
    let mid = plot.y + plot.h / 2;
    bmp.hline(plot.x, plot.right(), mid, GRID);
    bmp.hline(plot.x, plot.right(), plot.y, GRID);
    let mut lx = inner.x + 3;
    lx = face.draw(bmp, lx, inner.y + 1, &c.caption, color::WINDOW_TEXT) + 8;
    // the legend: a square in the colour of each series and its name
    let square = (face.height() / 2).max(4);
    for s in c.series.iter().filter(|s| !s.name.is_empty()) {
        let sy = inner.y + 1 + (face.height() - square) / 2;
        bmp.fill_rect(Rect::new(lx, sy, square, square), s.color);
        lx = face.draw(bmp, lx + square + 3, inner.y + 1, &s.name, color::BTN_SHADOW) + 8;
    }
    let scale = format!("{} {}", number(top), c.unit);
    let w = face.text_width(&scale);
    face.draw(bmp, inner.right() - 3 - w, inner.y + 1, &scale, color::BTN_SHADOW);
    // sample i of n (the last at the right edge) covers x(i)..x(i + 1)
    let x = |i: usize, n: usize| plot.x + (plot.w as usize * (span + i - n) / span) as i32;
    let y = |v: f64| {
        plot.bottom() - 1 - ((v / top).clamp(0.0, 1.0) * (plot.h - 1) as f64).round() as i32
    };
    for s in &c.series {
        let values = shown(s);
        let n = values.len();
        let mut last: Option<i32> = None;
        for (i, &v) in values.iter().enumerate() {
            let (x0, x1, y1) = (x(i, n), x(i + 1, n), y(v));
            if s.filled {
                bmp.fill_rect(Rect::new(x0, y1, (x1 - x0).max(1), plot.bottom() - y1), s.color);
            } else {
                if let Some(y0) = last {
                    bmp.vline(x0, y0.min(y1), y0.max(y1) + 1, s.color);
                }
                bmp.hline(x0, x1.max(x0 + 1), y1, s.color);
            }
            last = Some(y1);
        }
    }
}

/// A picture of values (`widget::Plot`): framed as a [`chart`], the caption top left, the grid
/// with its numbers below, and the curve or the points.
pub fn plot(bmp: &mut Bitmap, r: Rect, p: &Plot, face: &Face) {
    bmp.fill_rect(r, color::WINDOW);
    bmp.frame2(r, color::BTN_SHADOW, color::BTN_HIGHLIGHT);
    let inner = r.inflate(-1, -1);
    let th = face.height() + 2;
    let above = if p.caption.is_empty() { 1 } else { th };
    let below = if p.ticks.iter().any(|t| !t.1.is_empty()) { th } else { 1 };
    let mut area = Rect::new(inner.x + 1, inner.y + above, inner.w - 2, inner.h - above - below);
    if let PlotShape::Points(_) = p.shape {
        let side = area.w.min(area.h);
        area = Rect::new(area.x + (area.w - side) / 2, area.y, side, side);
    }
    if area.w <= 1 || area.h <= 1 {
        return;
    }
    face.draw(bmp, inner.x + 3, inner.y + 1, &p.caption, color::WINDOW_TEXT);
    let part = |of: i32, v: f32| ((of - 1) as f32 * v.clamp(0.0, 1.0)).round() as i32;
    for (at, text) in &p.ticks {
        let x = area.x + part(area.w, *at);
        bmp.vline(x, area.y, area.bottom(), GRID);
        let w = face.text_width(text);
        let left = (x - w / 2).min(inner.right() - 3 - w).max(inner.x + 3);
        face.draw(bmp, left, area.bottom() + 1, text, color::BTN_SHADOW);
    }
    for at in &p.lines {
        bmp.hline(area.x, area.right(), area.bottom() - 1 - part(area.h, *at), GRID);
    }
    match &p.shape {
        PlotShape::Rows { width, values, next, at, marks } => {
            rows(bmp, area, *width, values, (*next, *at));
            for at in marks {
                let x = area.x + part(area.w, *at);
                bmp.with_dark(false, |bmp| {
                    for y in (area.y..area.bottom()).step_by(4) {
                        bmp.blend(x, y, color::WINDOW, 0xA0);
                    }
                });
            }
        }
        PlotShape::Curve(values) if !values.is_empty() => {
            for x in 0..area.w {
                let v = values[x as usize * values.len() / area.w as usize];
                let y = area.bottom() - 1 - part(area.h, v);
                bmp.vline(area.x + x, y, area.bottom(), p.color);
            }
        }
        PlotShape::Curve(_) => {}
        PlotShape::Points(points) => {
            // (at every scale large enough to see)
            let size = (face.height() / 5).max(3);
            for [x, y] in points {
                let x = area.x + part(area.w, (x + 1.0) / 2.0) - size / 2;
                let y = area.bottom() - 1 - part(area.h, (y + 1.0) / 2.0) - size / 2;
                bmp.fill_rect(Rect::new(x, y, size, size), p.color);
            }
        }
    }
}

/// The rows of [`PlotShape::Rows`] with their count (`next`, `at`); `area` below the last one is
/// dark. Their colours are the same in dark windows.
fn rows(bmp: &mut Bitmap, area: Rect, width: usize, values: &[u8], (next, at): (u64, f64)) {
    let px = bmp.px_rect(area);
    let factor = f64::from(bmp.scale().factor());
    let rows: Vec<&[u8]> = values.chunks_exact(width.max(1)).collect();
    // (row n covers the pixels from n to n + 1 times the factor, wherever the picture is: at 150 %
    // a row keeps its one or two pixels while it moves)
    let top = (at * factor).ceil();
    let row = |line: i32| {
        let n = (top - 1.0 - f64::from(line)) / factor;
        let back = next.checked_sub(n.max(0.0) as u64).filter(|_| n >= 0.0)?;
        rows.len().checked_sub(back as usize).and_then(|i| rows.get(i)).copied()
    };
    let mut colors = vec![heat(0); px.w as usize];
    let mut last = None;
    for line in 0..px.h {
        let row = row(line);
        if line == 0 || row != last {
            for (x, c) in colors.iter_mut().enumerate() {
                *c = heat(row.map_or(0, |r| r[x * width / px.w as usize]));
            }
            last = row;
        }
        for (x, &c) in (px.x..).zip(&colors) {
            bmp.put_px(x, px.y + line, c);
        }
    }
}

/// The colour of a value of [`PlotShape::Rows`]: from a dark blue over blue, green and yellow to
/// red.
fn heat(v: u8) -> Rgb {
    const STEPS: [Rgb; 6] = [
        Rgb::hex(0x04_0830),
        Rgb::hex(0x10_3A9E),
        Rgb::hex(0x18_A0B8),
        Rgb::hex(0x5C_D060),
        Rgb::hex(0xF8_E040),
        Rgb::hex(0xF0_4820),
    ];
    let at = usize::from(v) * (STEPS.len() - 1);
    let next = STEPS[(at / 255 + 1).min(STEPS.len() - 1)];
    color::mix(STEPS[at / 255], next, (at % 255) as f32 / 255.0)
}

/// The grid lines of a chart.
const GRID: Rgb = Rgb::hex(0xE0E0E0);

/// A number for a chart's scale: without decimals from 1 on ("2000"), else as few as needed
/// ("0.5").
fn number(v: f64) -> String {
    if v >= 1.0 { format!("{v:.0}") } else { format!("{v}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::Scale;

    #[test]
    fn the_top_of_a_chart_is_a_round_number() {
        let tops: Vec<f64> =
            [0.0, 0.3, 1.0, 1.5, 7.0, 120.0, 4999.0, f64::NAN].into_iter().map(chart_top).collect();
        assert_eq!(tops, [1.0, 0.5, 1.0, 2.0, 10.0, 200.0, 5000.0, 1.0]);
        assert_eq!((number(5000.0), number(0.5)), ("5000".to_string(), "0.5".to_string()));
    }

    /// A curve from edge to edge, points on a square around the middle.
    #[test]
    fn a_plot_draws_a_curve_or_points() {
        let Some(fonts) = crate::console::tests::fonts() else { return };
        let face = fonts.dialog(false);
        let ink = Rgb::hex(0x2F6FD0);
        let draw_with = |caption: &str, shape: PlotShape| {
            let caption = caption.into();
            let p = Plot { caption, color: ink, shape, ticks: Vec::new(), lines: Vec::new() };
            let mut b = Bitmap::new(204, 80, color::BTN_FACE);
            plot(&mut b, Rect::new(0, 0, 204, 80), &p, &face);
            b
        };
        let draw = |shape| draw_with("Plot", shape);
        let (left, top, bottom) = (2, 1 + face.height() + 2, 77);
        let b = draw(PlotShape::Curve(vec![0.0, 1.0]));
        assert_eq!(b.get(left, bottom), Some(ink), "0 is the lowest line");
        assert_eq!(b.get(left, bottom - 1), Some(color::WINDOW));
        assert_eq!(b.get(left + 199, top), Some(ink), "1 is the whole height");
        let b = draw(PlotShape::Points(vec![[0.0, 0.0]]));
        let side = bottom + 1 - top;
        assert_eq!(b.get(left + (200 - side) / 2 + side / 2, top + side / 2), Some(ink));
        // the newer row at the top, the older one below it, then nothing
        let values = vec![255, 0, 0, 255];
        let rows = |at| PlotShape::Rows {
            width: 2,
            values: values.clone(),
            next: 9,
            at,
            marks: Vec::new(),
        };
        let b = draw(rows(9.0));
        let (hot, cold) = (Some(heat(255)), Some(heat(0)));
        assert_eq!((b.get(left, top), b.get(left + 199, top)), (cold, hot));
        assert_eq!((b.get(left, top + 1), b.get(left + 199, top + 1)), (hot, cold));
        assert_eq!((b.get(left, top + 2), b.get(left, bottom)), (cold, cold));
        // without a caption from the top; the newest row is not seen yet
        let b = draw_with("", rows(8.0));
        assert_eq!((b.get(left, 2), b.get(left + 199, 2)), (hot, cold));
        assert_eq!((b.get(left + 199, 3), b.get(left, bottom)), (cold, cold));
        let far = draw(PlotShape::Points(vec![[9.0, -9.0]]));
        assert_eq!(far.get(left + (200 + side) / 2 - 1, bottom), Some(ink), "kept on the edge");
    }

    /// At a display scale the rows move by a pixel at a time, and each keeps its height.
    #[test]
    fn rows_move_by_less_than_a_row() {
        let column = |dpi: u32, at: f64| {
            let mut b = Bitmap::with_scale(4, 8, color::BTN_FACE, Scale::from_dpi(dpi));
            rows(&mut b, Rect::new(0, 0, 4, 8), 1, &[255, 0, 255, 0], (4, at));
            let hot = |y| b.get_px(0, y) == Some(heat(255));
            (0..b.height() as i32).map(|y| if hot(y) { '#' } else { '.' }).collect::<String>()
        };
        assert_eq!(column(192, 4.0), "..##..##........");
        assert_eq!(column(192, 3.5), ".##..##.........");
        assert_eq!(column(192, 3.0), "##..##..........");
        // rows of two pixels and one
        assert_eq!(column(144, 4.0), ".##.##......");
        assert_eq!(column(144, 3.5), ".##.##......");
        assert_eq!(column(144, 3.0), "##.##.......");
    }

    /// The newest sample at the right edge, a filled series from the bottom up to its value,
    /// a line at its value.
    #[test]
    fn a_chart_draws_its_series_from_the_right() {
        let Some(fonts) = crate::console::tests::fonts() else { return };
        let face = fonts.dialog(false);
        let (fill, line) = (Rgb::hex(0x2E9E4F), Rgb::hex(0x2F6FD0));
        let c = Chart {
            caption: "Durchsatz".into(),
            series: vec![
                Series {
                    name: "rx".into(),
                    color: fill,
                    values: vec![0.0, 50.0, 100.0],
                    filled: true,
                },
                Series {
                    name: "tx".into(),
                    color: line,
                    values: vec![20.0, 20.0, 20.0],
                    filled: false,
                },
            ],
            span: 100,
            min_top: 10.0,
            unit: "B/s".into(),
        };
        let r = Rect::new(0, 0, 202, 80);
        let mut b = Bitmap::new(202, 80, color::BTN_FACE);
        chart(&mut b, r, &c, &face);
        // the plot: 200 px for 100 samples, 2 px each, the last at the right edge
        let th = face.height() + 2;
        let plot = Rect::new(2, 1 + th, 198, 80 - 2 - th - 1);
        let bottom = plot.bottom() - 1;
        assert_eq!(b.get(plot.right() - 1, bottom), Some(fill), "the newest sample");
        assert_eq!(b.get(plot.right() - 1, plot.y + 1), Some(fill), "100 of 100: full height");
        assert_eq!(b.get(plot.right() - 7, bottom - 1), Some(color::WINDOW), "before the first");
        let y20 = bottom - ((plot.h - 1) as f64 * 0.2).round() as i32;
        assert_eq!(b.get(plot.right() - 5, y20), Some(line), "tx 20 of 100");
    }
}
