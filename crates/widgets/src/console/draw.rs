//! Painting a console: its lines, gutter, selection, matches, caret and scroll bar.

use super::*;

/// Mixes two colours: the weighted sum per channel, truncated.
pub(super) fn weighted(a: Rgb, wa: f32, b: Rgb) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 * wa + y as f32 * (1.0 - wa)) as u8;
    Rgb::new(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Paints the console into `r` (its whole client area, scroll bar included). The glyphs are
/// `Face::leading` below the top of their line (Paxon.ttf has a pixel more above and below the
/// cell at 12 px: a 14 px line).
pub fn paint(bmp: &mut Bitmap, r: Rect, buf: &Buffer, face: &Face, bg: Rgb) {
    paint_focused(bmp, r, buf, face, bg, false);
}

/// `paint` of a console that may have the focus: then the lines of a mailbox list
/// at the caret or in the selection have a grey background.
pub fn paint_focused(bmp: &mut Bitmap, r: Rect, buf: &Buffer, face: &Face, bg: Rgb, focused: bool) {
    let view = View::new(r, face);
    let (cw, ch) = (view.cw, view.ch);
    let scrolls = view.scrolls(buf);
    let text_w = view.text_width(buf);
    let origin = buf.origin(&view);

    let gutter = weighted(color::BTN_HIGHLIGHT, 0.8, color::BTN_FACE);
    let gutter_line = weighted(color::BTN_SHADOW, 0.6, color::BTN_FACE);
    let list_bg = weighted(color::BTN_HIGHLIGHT, 0.4, color::BTN_FACE);
    let caret_y = buf.caret(&view).1;
    bmp.with_clip(Rect::new(r.x, r.y, text_w, r.h), |b| {
        b.fill_rect(Rect::new(0, 0, text_w, r.h), bg);
        b.fill_rect(Rect::new(0, 0, GUTTER - 2, r.h), gutter);
        b.vline(GUTTER - 2, 0, r.h, gutter_line);
        let visible = (r.h + ch - 1) / ch;
        for j in 0..visible {
            let y_line = origin + j as usize;
            let Some(line) = buf.lines.get(y_line) else { break };
            let head = buf.heads.get(y_line).copied().unwrap_or_default();
            // a mailbox list line at the caret or in the selection
            let yl = y_line as i32;
            let in_list = head.line_type == 1
                && focused
                && match buf.sight.selection {
                    None => yl == caret_y,
                    Some(s) => yl >= s.top && yl <= s.bottom,
                };
            if in_list {
                b.fill_rect(Rect::new(GUTTER, j * ch, text_w - GUTTER, ch), list_bg);
            }
            if head.image > 0
                && let Some(v) = gutter_images()
            {
                v.draw(
                    b,
                    (GUTTER - GUTTER_IMAGE_WIDTH) / 2 - 1,
                    (ch - GUTTER_IMAGE_HEIGHT) / 2 + j * ch,
                    head.image as usize,
                    |c, _| c,
                );
            }
            paint_line(b, &view, j, buf, (y_line, line), face);
        }
        let row = (buf.rows - 1) as i32 - origin as i32;
        if row < visible {
            let cx = buf.cursor_x as i32;
            b.fill_rect(
                Rect::new(cx * cw + 1 + GUTTER, (row + 1) * ch - 4, cw - 1, 2),
                Rgb::hex(0x808080),
            );
        }
    });
    if scrolls {
        scrollbar::paint(bmp, view.bar_rect(), true, &buf.range(&view), &buf.sight.bar, true);
    }
}

/// Paints `line`, line `y_line` of `buf`, in row `j` of the view, the selected cells over the
/// whole line height. When every character keeps to its cell (`Face::fits_cell`) the
/// selection is one rectangle and the text is drawn in runs of one colour; cells then share
/// no pixels, so this paints exactly what drawing cell by cell paints (the fallback).
pub(super) fn paint_line(
    b: &mut Bitmap,
    view: &View,
    j: i32,
    buf: &Buffer,
    (y_line, line): (usize, &[(char, u8)]),
    face: &Face,
) {
    let (cw, ch) = (view.cw, view.ch);
    let (top, y) = (j * ch, j * ch + face.leading().0);
    let x = |k: usize| GUTTER + k as i32 * cw;
    let selected =
        |k: usize| buf.sight.selection.is_some_and(|s| s.contains(k as i32, y_line as i32));
    // the matches of a search: a background and black text, drawn as they are
    let matches = buf.matches_in_line(y_line);
    let matched = |k: usize| !selected(k) && matches.iter().any(|&(a, e)| (a..e).contains(&k));
    for &(a, e) in &matches {
        b.with_dark(false, |b| {
            b.fill_rect(Rect::new(x(a), top, x(e) - x(a), ch), MATCH_BACKGROUND)
        });
    }
    let fg = |k: usize| match (selected(k), matched(k)) {
        (true, _) => color::HIGHLIGHT_TEXT,
        (false, true) => MATCH_TEXT,
        (false, false) => buf.palette[line[k].1 as usize & 15],
    };
    // text in `colour`, as it is in a match
    let draw = |b: &mut Bitmap, k: usize, text: &str, colour: Rgb| {
        b.with_dark(b.dark() && !matched(k), |b| face.draw(b, x(k), y, text, colour));
    };
    // web addresses are underlined in the colour of their characters; the line may cover a "_",
    // which nobody takes for a blank there
    let underline_links = |b: &mut Bitmap| {
        let uy = (y + face.ascent() + 2).min(top + ch - 1);
        for link in buf.links_in_line(y_line) {
            for k in link.start..link.end {
                b.hline(x(k), x(k + 1), uy, fg(k));
            }
        }
    };
    let scale = b.scale();
    if !line.iter().all(|&(c, _)| face.fits_cell(c, cw, scale)) {
        for (k, &(c, _)) in line.iter().enumerate() {
            if selected(k) {
                b.fill_rect(Rect::new(x(k), top, cw, ch), color::HIGHLIGHT);
            }
            draw(b, k, c.encode_utf8(&mut [0u8; 4]), fg(k));
        }
        underline_links(b);
        return;
    }
    // the cells from `k` on for which `key` is the same as for `k`
    let run_end = |k: usize, key: &dyn Fn(usize) -> bool| {
        (k..line.len()).find(|&e| !key(e)).unwrap_or(line.len())
    };
    let mut k = 0;
    while k < line.len() {
        let sel = selected(k);
        let end = run_end(k, &|e| selected(e) == sel);
        if sel {
            b.fill_rect(Rect::new(x(k), top, x(end) - x(k), ch), color::HIGHLIGHT);
        }
        k = end;
    }
    let mut text = String::new();
    let mut k = 0;
    while k < line.len() {
        let (colour, m) = (fg(k), matched(k));
        let end = run_end(k, &|e| fg(e) == colour && matched(e) == m);
        text.clear();
        text.extend(line[k..end].iter().map(|&(c, _)| c));
        draw(b, k, &text, colour);
        k = end;
    }
    underline_links(b);
}

/// Paints the text caret over a console painted by `paint` (same arguments): a line one pixel
/// wide and a line high that inverts what is under it (`CreateCaret` with `SM_CXBORDER`). Paint
/// it only while the console has the focus and the caret is in its visible blink phase.
pub fn paint_caret(bmp: &mut Bitmap, r: Rect, buf: &Buffer, face: &Face) {
    let view = View::new(r, face);
    let (cx, cy) = buf.caret(&view);
    let row = cy - buf.origin(&view) as i32;
    let x = GUTTER + cx * view.cw;
    bmp.with_clip(Rect::new(r.x, r.y, view.text_width(buf), r.h), |b| {
        b.invert_rect(Rect::new(x, row * view.ch, 1, view.ch));
    });
}
