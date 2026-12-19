//! Read-only rich text: a small RTF reader (paragraphs with left,
//! first line and right indent and tab stops; runs bold or not, in a point size) and a painter.
//! Enough for Paxon's help texts (`SendFileVariables.rtf`); fonts and colours of the RTF are
//! not used, the text takes the control's font.

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::font::{Face, Fonts, ScaledFonts};

/// A piece of text in one look.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub bold: bool,
    /// Size in half points (`\fs`).
    pub size: i32,
    pub text: String,
}

/// A paragraph; indents and tab stops in twips.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Para {
    pub left: i32,
    pub first: i32,
    pub right: i32,
    pub tabs: Vec<i32>,
    pub runs: Vec<Run>,
    /// The size at its end (`\par`): the height of an empty paragraph.
    pub size: i32,
}

#[derive(Clone, Copy)]
struct CharState {
    bold: bool,
    size: i32,
    /// Inside a destination that is not text (font table, `{\* …}`, …).
    skip: bool,
}

/// A formatted text, read once when it is set (an edit's `rich_text`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichText {
    pub paras: Vec<Para>,
}

impl RichText {
    /// The text of RTF source (Windows-1252).
    pub fn new(rtf: &[u8]) -> RichText {
        RichText { paras: parse(rtf) }
    }
}

/// The paragraphs of an RTF text (Windows-1252).
pub fn parse(rtf: &[u8]) -> Vec<Para> {
    let mut out = Vec::new();
    let mut para = Para::default();
    let mut state = CharState { bold: false, size: 24, skip: false };
    let mut stack = Vec::new();
    let mut i = 0;
    let push = |para: &mut Para, s: &CharState, c: char| {
        if s.skip {
            return;
        }
        match para.runs.last_mut() {
            Some(r) if r.bold == s.bold && r.size == s.size => r.text.push(c),
            _ => para.runs.push(Run { bold: s.bold, size: s.size, text: c.to_string() }),
        }
    };
    while i < rtf.len() {
        let b = rtf[i];
        i += 1;
        match b {
            b'{' => stack.push(state),
            b'}' => {
                state = stack.pop().unwrap_or(state);
                // the end of the document
                if stack.is_empty() {
                    break;
                }
            }
            0..=0x1f => {}
            b'\\' => {
                let Some(&c) = rtf.get(i) else { break };
                if !c.is_ascii_alphabetic() {
                    i += 1;
                    match c {
                        b'\'' => {
                            let hex = std::str::from_utf8(rtf.get(i..i + 2).unwrap_or(b""))
                                .ok()
                                .and_then(|h| u8::from_str_radix(h, 16).ok());
                            i += 2;
                            if let Some(v) = hex {
                                push(&mut para, &state, cp1252(v));
                            }
                        }
                        b'*' => state.skip = true,
                        b'\\' | b'{' | b'}' => push(&mut para, &state, c as char),
                        b'~' => push(&mut para, &state, '\u{a0}'),
                        _ => {}
                    }
                    continue;
                }
                let start = i;
                while rtf.get(i).is_some_and(u8::is_ascii_alphabetic) {
                    i += 1;
                }
                let word = std::str::from_utf8(&rtf[start..i]).unwrap_or("");
                let num_start = i;
                if rtf.get(i) == Some(&b'-') {
                    i += 1;
                }
                while rtf.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                let arg: Option<i32> = std::str::from_utf8(&rtf[num_start..i])
                    .ok()
                    .filter(|s| !s.is_empty() && *s != "-")
                    .and_then(|s| s.parse().ok());
                if rtf.get(i) == Some(&b' ') {
                    i += 1;
                }
                match word {
                    "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header"
                    | "footer" => state.skip = true,
                    "par" if !state.skip => {
                        para.size = state.size;
                        let next = Para {
                            left: para.left,
                            first: para.first,
                            right: para.right,
                            tabs: para.tabs.clone(),
                            ..Para::default()
                        };
                        out.push(std::mem::replace(&mut para, next));
                    }
                    "pard" => {
                        para.left = 0;
                        para.first = 0;
                        para.right = 0;
                        para.tabs.clear();
                    }
                    "plain" => {
                        state.bold = false;
                        state.size = 24;
                    }
                    "b" => state.bold = arg != Some(0),
                    "fs" => state.size = arg.unwrap_or(24),
                    "li" => para.left = arg.unwrap_or(0),
                    "fi" => para.first = arg.unwrap_or(0),
                    "ri" => para.right = arg.unwrap_or(0),
                    "tx" => para.tabs.extend(arg),
                    "tab" => push(&mut para, &state, '\t'),
                    "line" => push(&mut para, &state, '\n'),
                    _ => {}
                }
            }
            // a raw byte of the ANSI code page, as `\'hh`
            _ => push(&mut para, &state, cp1252(b)),
        }
    }
    if !para.runs.is_empty() {
        para.size = state.size;
        out.push(para);
    }
    out
}

/// A byte of Windows-1252.
fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => HIGH[(b - 0x80) as usize],
        _ => b as char,
    }
}

/// Twips to logical pixels (96 dpi).
fn px(twips: i32) -> i32 {
    (twips as f32 / 15.0).round() as i32
}

/// The font height of `size` half points: points to pixels at 96 dpi, negative (the
/// character height).
fn height(size: i32) -> i32 {
    -((size as f32 * 96.0 / 144.0).round() as i32).max(1)
}

/// The face of `font` in `size` half points.
fn face(fonts: &Fonts, font: &str, size: i32, bold: bool) -> Face {
    fonts.face(font, height(size), bold)
}

/// A word (or a tab, or the space after a word) placed on a line.
struct Piece {
    x: i32,
    text: String,
    bold: bool,
    size: i32,
}

/// The lines of a paragraph wrapped to `width`: each its pieces and its height.
fn layout(fonts: &Fonts, font: &str, p: &Para, width: i32) -> Vec<(Vec<Piece>, i32)> {
    let mut lines: Vec<(Vec<Piece>, i32)> = Vec::new();
    let left = px(p.left);
    let mut line: Vec<Piece> = Vec::new();
    let mut x = px(p.left + p.first);
    let mut height = face(fonts, font, p.size, false).height();
    // tab stops: the given ones, and the left indent for a hanging first line
    let mut stops: Vec<i32> = p.tabs.iter().map(|&t| px(t)).collect();
    if p.first < 0 {
        stops.push(left);
    }
    stops.sort_unstable();
    let mut first_piece = true;
    for run in &p.runs {
        let f = face(fonts, font, run.size, run.bold);
        if first_piece {
            height = f.height();
        }
        let mut word = String::new();
        let flush = |word: &mut String,
                     line: &mut Vec<Piece>,
                     lines: &mut Vec<(Vec<Piece>, i32)>,
                     x: &mut i32,
                     height: &mut i32| {
            if word.is_empty() {
                return;
            }
            let w = f.text_width(word);
            let trailing = word.trim_end().len() != word.len();
            let ink = f.text_width(word.trim_end());
            if *x + ink > width && !line.is_empty() {
                lines.push((std::mem::take(line), *height));
                *x = left;
                *height = f.height();
            }
            line.push(Piece { x: *x, text: word.clone(), bold: run.bold, size: run.size });
            *x += if trailing { w } else { ink };
            *height = (*height).max(f.height());
            word.clear();
        };
        for c in run.text.chars() {
            match c {
                '\t' => {
                    flush(&mut word, &mut line, &mut lines, &mut x, &mut height);
                    x = stops.iter().copied().find(|&s| s > x).unwrap_or(x + 48);
                }
                '\n' => {
                    flush(&mut word, &mut line, &mut lines, &mut x, &mut height);
                    lines.push((std::mem::take(&mut line), height));
                    x = left;
                }
                ' ' => {
                    word.push(' ');
                    flush(&mut word, &mut line, &mut lines, &mut x, &mut height);
                }
                c => word.push(c),
            }
        }
        flush(&mut word, &mut line, &mut lines, &mut x, &mut height);
        first_piece = false;
    }
    lines.push((line, height));
    lines
}

/// Draws `paras` into `r` in the font `font`, from line `top` on (scrolled); returns the
/// number of lines.
pub fn paint(
    bmp: &mut Bitmap,
    fonts: ScaledFonts<'_>,
    r: Rect,
    paras: &[Para],
    font: &str,
    color: Rgb,
    top: usize,
) -> usize {
    let mut y = r.y;
    let mut n = 0;
    bmp.with_clip(r, |bmp| {
        for p in paras {
            let width = r.w - px(p.right);
            for (pieces, h) in layout(fonts.logical(), font, p, width) {
                if n >= top {
                    // the pieces of a line share their baseline
                    let ascent = pieces
                        .iter()
                        .map(|q| face(fonts.logical(), font, q.size, q.bold).ascent())
                        .max()
                        .unwrap_or(0);
                    for q in &pieces {
                        let f = fonts.face(font, height(q.size), q.bold);
                        f.draw(bmp, r.x + q.x, y + ascent - f.ascent(), &q.text, color);
                    }
                    y += h;
                }
                n += 1;
            }
        }
    });
    n
}

/// The number of lines of `paras` in a width of `w`.
pub fn line_count(fonts: &Fonts, w: i32, paras: &[Para], font: &str) -> usize {
    paras.iter().map(|p| layout(fonts, font, p, w - px(p.right)).len()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DE: &[u8] = br"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\fswiss Segoe UI;}}
\viewkind4\uc1\pard\li57\ri57\tx398\f0\fs8\par
\b\fs16 Info: \b0 Folgende Platzhalter k\'f6nnen verwendet werden:\par
\pard\fi-341\li398\ri57\tx398\fs8\par
\b\fs16 %o\b0\tab Dateiname\par
}";

    #[test]
    fn paragraphs_runs_and_indents() {
        let p = parse(DE);
        assert_eq!(p.len(), 4);
        assert!(p[0].runs.is_empty());
        assert_eq!((p[0].size, p[0].left, p[0].right), (8, 57, 57));
        assert_eq!(
            p[1].runs,
            [
                Run { bold: true, size: 16, text: "Info: ".into() },
                Run {
                    bold: false,
                    size: 16,
                    text: "Folgende Platzhalter können verwendet werden:".into()
                },
            ]
        );
        assert_eq!((p[2].left, p[2].first, p[2].tabs.clone()), (398, -341, vec![398]));
        assert_eq!(p[3].runs[1].text, "\tDateiname");
    }

    #[test]
    fn raw_bytes_are_windows_1252() {
        // 0x80 is the euro sign and 0x96 the en dash, not the C1 controls of Latin-1
        let p = parse(b"{\\rtf1 5 \x80 \x96 \xfc\\'80}");
        assert_eq!(p[0].runs[0].text, "5 \u{20ac} \u{2013} \u{fc}\u{20ac}");
    }

    #[test]
    fn groups_and_destinations() {
        let rtf = br"{\rtf1{\fonttbl{\f1 Arial;}}{\colortbl;\red0;}{\*\panose 0202}\pard\plain
{\b\fs16 Information: }{\fs16 Ces macros peuvent \'eatre utilis\'e9es
\par }}";
        let p = parse(rtf);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].runs[0], Run { bold: true, size: 16, text: "Information: ".into() });
        assert_eq!(p[0].runs[1].text, "Ces macros peuvent être utilisées");
    }

    #[test]
    fn hanging_indent_and_tabs() {
        let fonts = Fonts::new(None, &[]);
        let p = parse(DE);
        let lines = layout(&fonts, "Segoe UI", &p[3], 160);
        assert_eq!(lines.len(), 1);
        let (pieces, _) = &lines[0];
        // the first line starts 57 twips in, the text after the tab at the stop of 398 twips
        assert_eq!(pieces[0].x, 4);
        assert_eq!(pieces[1].x, 27);
        // a long paragraph wraps at the left indent
        let lines = layout(&fonts, "Segoe UI", &p[1], 120);
        assert!(lines.len() > 1);
        assert_eq!(lines[1].0[0].x, 4);
    }
}
