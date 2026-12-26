//! The room between the controls of the dialogs and between them and the frames around them
//! (window, tab page, group box, panel with an edge), in every language, in Selawik and (where
//! the system has it) Segoe UI, measured as the controls are seen: a label by its lines of text
//! in the dialog font (a line as high as the font, 16 px in Segoe UI 9 and Selawik, not the
//! 13 px of the Delphi forms), a check box or radio button to the end of its caption.
//!
//! The rules (pixels at 100 %):
//! - below a label, before the control under it: [`BELOW_LABEL`];
//! - between other controls one above the other: [`BETWEEN`]; none between the lines of one
//!   text (labels) and between check boxes or radio buttons of one list;
//! - between controls side by side (a label left of its field included): [`BESIDE`]; none
//!   between the swatches of the colour grid and before an up-down control;
//! - from the edge of a window, a tab page, a group box or a panel with an edge: [`MARGIN`],
//!   below a group box's caption [`BELOW_CAPTION`]; separators go where they like.
//!
//! And the lines the controls stand on: the seen edges of two controls (fields, lists, buttons,
//! group boxes, panels with an edge) are on one line or [`NEARLY`] pixels and more apart, left
//! and right where one is below the other, top and bottom where they are side by side; and what
//! is in one row (a label and its field) has one middle.

use i18n::Language;
use paxon::forms::{settings, stations};
use std::path::Path;
use std::sync::Mutex;
use widgets::bitmap::Rect;
use widgets::theme::{caption_width, wrap_words};
use widgets::widget::{Edge, HAlign, Kind, VAlign};
use widgets::{Control, Face, Fonts};

/// Room below a label's text before the control under it.
const BELOW_LABEL: i32 = 3;
/// Room between two controls one above the other.
const BETWEEN: i32 = 4;
/// Room between two controls side by side.
const BESIDE: i32 = 4;
/// Room inside a window, tab page, group box or panel with an edge.
const MARGIN: i32 = 6;
/// Room below the caption of a group box.
const BELOW_CAPTION: i32 = 2;
/// Edges closer than this without being on one line look like a mistake (pixels).
const NEARLY: i32 = 5;

/// The box of a check box or radio button and the room before its caption.
const BOX_AND_GAP: i32 = 13 + 4;

static LANGUAGE: Mutex<()> = Mutex::new(());

/// The fonts: Paxon.fon of the repository, the dialog font of the system.
fn fonts() -> Fonts {
    let fon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    Fonts::new(Some(&fon), &[])
}

/// The dialogs as the program shows them: the settings dialog with all its pages and the
/// station database with its forms (both checked with the forms put onto their pages).
fn all_forms(lang: Language, fonts: &Fonts) -> Vec<(String, Control)> {
    let mut composed: Vec<&str> = settings::PAGES.iter().map(|(sub, _)| *sub).collect();
    composed.extend([settings::id::FORM, stations::id::FORM]);
    composed.extend(stations::FRAMES.iter().map(|(sub, _)| *sub));
    let mut out: Vec<(String, Control)> = paxon::forms::ALL
        .iter()
        .filter(|(name, _)| !composed.contains(name) && !NOT_DIALOGS.contains(name))
        .map(|(name, build)| (name.to_string(), build(lang, fonts)))
        .collect();
    out.push((settings::id::FORM.to_string(), paxon::settings_form::compose(lang, fonts)));
    out.push((stations::id::FORM.to_string(), stations::compose(lang, fonts)));
    out
}

/// Forms that are no dialogs: the main window, the splash picture, and a popup that is one
/// control in a thin frame (the progress of the database).
const NOT_DIALOGS: &[&str] = &["main", "splash", "station_progress"];

/// A control as seen: where its text or frame is, in the form's coordinates.
#[derive(Clone)]
struct Seen {
    path: String,
    rect: Rect,
    ink: Rect,
    class: Class,
    /// The page of pages without tabs (a wizard's) the control is on: controls on two
    /// different pages are never seen together.
    layer: Option<String>,
}

/// Pages shown one at a time without tabs: their controls are measured against the frame
/// around them.
fn bare_pages(c: &Control) -> bool {
    match &c.kind {
        Kind::Tabs(t) => t.hidden,
        Kind::Stack(_) => true,
        _ => false,
    }
}

fn together(a: &Seen, b: &Seen) -> bool {
    a.layer.is_none() || b.layer.is_none() || a.layer == b.layer
}

/// What the rules make of a control.
#[derive(Clone, Copy, PartialEq)]
enum Class {
    Label,
    /// A check box or radio button: a row of a list of choices, one below the other.
    Choice,
    /// A field of the colour grid, close to its neighbours on purpose.
    Swatch,
    /// A bevel line: a separator, drawn as close as it likes.
    Line,
    /// An up-down control: it sits on the field it counts.
    UpDown,
    Other,
}

fn class(c: &Control) -> Class {
    match c.kind {
        Kind::Label(_) => Class::Label,
        Kind::CheckBox(_) | Kind::RadioButton(_) => Class::Choice,
        Kind::ColorButton => Class::Swatch,
        Kind::Line(_) => Class::Line,
        Kind::UpDown(_) => Class::UpDown,
        _ => Class::Other,
    }
}

/// The room `b` wants from `a` before it, or None where no rule holds between them.
fn wanted(a: Class, b: Class, below: bool) -> Option<i32> {
    use Class::*;
    match (a, b) {
        (Line, _) | (_, Line) | (Swatch, Swatch) | (_, UpDown) => None,
        (Choice, Choice) if below => Some(0),
        // lines of one text
        (Label, Label) if below => Some(0),
        (Label, _) if below => Some(BELOW_LABEL),
        _ if below => Some(BETWEEN),
        _ => Some(BESIDE),
    }
}

fn overlap(a0: i32, a1: i32, b0: i32, b1: i32) -> bool {
    a0 < b1 && b0 < a1
}

/// Where the text of a label is, inside its rectangle `r`.
fn label_ink(c: &Control, r: Rect, face: &Face) -> Rect {
    let choice = match &c.kind {
        Kind::CheckBox(b) if !b.left_text => Some(&b.caption),
        Kind::RadioButton(b) if !b.left_text && !b.multiline => Some(&b.caption),
        _ => None,
    };
    if let Some(caption) = choice {
        // a check box or radio button reaches to the end of its caption
        let w = (BOX_AND_GAP + caption_width(caption, face)).min(r.w);
        return Rect::new(r.x, r.y, w, r.h);
    }
    let Kind::Label(l) = &c.kind else { return r };
    if l.caption.is_empty() {
        // a text the program sets: one line
        return Rect::new(r.x, r.y, r.w, r.h.max(face.height()));
    }
    let text = if l.accel { l.caption.clone() } else { l.caption.replace('&', "&&") };
    let lines: Vec<String> = if l.word_wrap {
        wrap_words(&text, r.w, face)
    } else {
        text.split('\n').map(|s| s.trim_end_matches('\r').to_string()).collect()
    };
    let h = face.height() * lines.len() as i32;
    let w = lines.iter().map(|s| caption_width(s, face)).max().unwrap_or(0).min(r.w);
    let y = match l.valign {
        VAlign::Top => r.y,
        VAlign::Center => r.y + (r.h - h) / 2,
        VAlign::Bottom => r.y + r.h - h,
    };
    let x = match l.align {
        HAlign::Left => r.x,
        HAlign::Center => r.x + (r.w - w) / 2,
        HAlign::Right => r.x + r.w - w,
    };
    Rect::new(x, y, w, h)
}

/// Whether `c` is a frame its children are measured against, and its inner margins (left,
/// top, right, bottom) as the rules want them.
fn frame(c: &Control, face: &Face) -> Option<[i32; 4]> {
    match &c.kind {
        Kind::Window(_) | Kind::TabPage(_) | Kind::StackPage => Some([MARGIN; 4]),
        Kind::GroupBox(g) => {
            let top = if g.caption.is_empty() { MARGIN } else { face.height() + BELOW_CAPTION };
            Some([MARGIN, top, MARGIN, MARGIN])
        }
        Kind::Panel(p)
            if p.outer_edge != Edge::None || p.inner_edge != Edge::None || p.single_border =>
        {
            Some([MARGIN; 4])
        }
        _ => None,
    }
}

/// The visible controls inside `c` (at `origin`) that are measured against it: the children,
/// and those of children that are no frame of their own (panels without an edge).
fn members(
    c: &Control,
    origin: (i32, i32),
    fonts: &Fonts,
    path: &str,
    layer: Option<&str>,
    out: &mut Vec<Seen>,
) {
    for child in c.children.iter().filter(|ch| ch.visible) {
        let r =
            Rect::new(origin.0 + child.rect.x, origin.1 + child.rect.y, child.rect.w, child.rect.h);
        let p = format!("{path}/{}", child.name);
        let face = child.face(fonts);
        if bare_pages(child) {
            for page in &child.children {
                let q = format!("{p}/{}", page.name);
                members(page, (r.x + page.rect.x, r.y + page.rect.y), fonts, &q, Some(&q), out);
            }
            continue;
        }
        let flat = matches!(&child.kind, Kind::Panel(_)) && frame(child, &face).is_none();
        if flat {
            members(child, (r.x, r.y), fonts, &p, layer, out);
            continue;
        }
        let ink = label_ink(child, r, &face);
        let layer = layer.map(str::to_string);
        out.push(Seen { path: p, rect: r, ink, class: class(child), layer });
    }
}

/// The findings in the frame `c` (its rectangle at `origin`) and in the frames inside it.
fn check(c: &Control, origin: (i32, i32), fonts: &Fonts, path: &str, out: &mut Vec<String>) {
    let path = format!("{path}/{}", c.name);
    if bare_pages(c) {
        // the pages are no frames: the frames on them are checked
        let at = (origin.0 + c.rect.x, origin.1 + c.rect.y);
        for page in &c.children {
            let p = format!("{path}/{}", page.name);
            for ch in page.children.iter().filter(|ch| ch.visible) {
                check(ch, (at.0 + page.rect.x, at.1 + page.rect.y), fonts, &p, out);
            }
        }
        return;
    }
    let face = c.face(fonts);
    let r = Rect::new(origin.0 + c.rect.x, origin.1 + c.rect.y, c.rect.w, c.rect.h);
    let (inner_origin, inner) = match &c.kind {
        // a window's children are placed in its client area
        Kind::Window(_) => ((0, 0), Rect::new(0, 0, c.rect.w, c.rect.h)),
        _ => ((r.x, r.y), r),
    };
    if let Some([left, mut top, right, bottom]) = frame(c, &face) {
        let mut seen = Vec::new();
        members(c, inner_origin, fonts, &path, None, &mut seen);
        // a panel with an edge around one control is a frame around a view, not a group
        let view = matches!(c.kind, Kind::Panel(_)) && seen.len() == 1;
        // a check box on the top line of a group box is its caption
        let caption = |s: &Seen| {
            matches!(c.kind, Kind::GroupBox(_))
                && s.class == Class::Choice
                && s.rect.y <= inner.y + 2
        };
        if seen.iter().any(caption) {
            top = face.height() + BELOW_CAPTION;
        }
        for s in seen.iter().filter(|s| s.class != Class::Line && !view && !caption(s)) {
            let i = s.ink;
            let name = &s.path[path.len()..];
            let edges = [
                ("left", i.x - inner.x, left),
                ("top", i.y - inner.y, top),
                ("right", inner.x + inner.w - (i.x + i.w), right),
                ("bottom", inner.y + inner.h - (i.y + i.h), bottom),
            ];
            for (edge, d, want) in edges.into_iter().filter(|(_, d, want)| d < want) {
                let short = want - d;
                out.push(format!("{path}: {name} {d} px from the {edge} edge, {short} short"));
            }
        }
        for b in &seen {
            // the nearest control above, and left
            let above = seen
                .iter()
                .filter(|a| a.path != b.path && together(a, b))
                .filter(|a| overlap(a.ink.x, a.ink.x + a.ink.w, b.ink.x, b.ink.x + b.ink.w))
                .filter(|a| a.rect.y < b.rect.y && a.ink.y + a.ink.h <= b.ink.y + b.ink.h / 2)
                .filter(|a| !rects_cross(a.rect, b.rect))
                .max_by_key(|a| a.ink.y + a.ink.h);
            if let Some(a) = above {
                let gap = b.ink.y - (a.ink.y + a.ink.h);
                if let Some(want) = wanted(a.class, b.class, true).filter(|&want| gap < want) {
                    out.push(format!(
                        "{path}: {} {gap} px below {}, {} short",
                        &b.path[path.len()..],
                        &a.path[path.len()..],
                        want - gap
                    ));
                }
            }
            let left_of = seen
                .iter()
                .filter(|a| a.path != b.path && together(a, b))
                .filter(|a| overlap(a.ink.y, a.ink.y + a.ink.h, b.ink.y, b.ink.y + b.ink.h))
                .filter(|a| a.ink.x < b.ink.x && a.ink.x + a.ink.w <= b.ink.x + b.ink.w / 2)
                .filter(|a| !rects_cross(a.rect, b.rect))
                .max_by_key(|a| a.ink.x + a.ink.w);
            if let Some(a) = left_of {
                let gap = b.ink.x - (a.ink.x + a.ink.w);
                if let Some(want) = wanted(a.class, b.class, false).filter(|&want| gap < want) {
                    out.push(format!(
                        "{path}: {} {gap} px right of {}, {} short",
                        &b.path[path.len()..],
                        &a.path[path.len()..],
                        want - gap
                    ));
                }
            }
        }
    }
    for child in c.children.iter().filter(|ch| ch.visible) {
        check(child, inner_origin_of(c, r), fonts, &path, out);
    }
}

fn inner_origin_of(c: &Control, r: Rect) -> (i32, i32) {
    match &c.kind {
        Kind::Window(_) => (0, 0),
        _ => (r.x, r.y),
    }
}

/// Two rectangles that share pixels: alternatives in one place (shown one at a time), or a
/// control over another on purpose.
fn rects_cross(a: Rect, b: Rect) -> bool {
    overlap(a.x, a.x + a.w, b.x, b.x + b.w) && overlap(a.y, a.y + a.h, b.y, b.y + b.h)
}

#[test]
fn every_dialog_leaves_room_between_its_controls_and_frames() {
    let _lock = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut found = Vec::new();
    // in Selawik (built in, everywhere), and in Segoe UI where the system has it
    let mut sets = vec![("Selawik", fonts().with_selawik())];
    if fonts().has_segoe() {
        sets.push(("Segoe UI", fonts()));
    }
    for (what, fonts) in &sets {
        for lang in Language::ALL {
            i18n::set_language(lang);
            for (name, form) in all_forms(lang, fonts) {
                let mut o = Vec::new();
                check(&form, (0, 0), fonts, "", &mut o);
                found
                    .extend(o.into_iter().map(|o| format!("{} {name}: {o} ({what})", lang.code())));
            }
        }
    }
    i18n::set_language(Language::German);
    assert!(found.is_empty(), "too little room:\n  {}", found.join("\n  "));
}

/// A control with edges to see, or None (labels, check boxes, lines, pictures, the pages of
/// tabs and what only holds other controls): the rectangle it is drawn in.
fn seen_edges(c: &Control, r: Rect, face: &Face) -> Option<Rect> {
    match &c.kind {
        // drawn a pixel inside its rectangle; left and right all buttons are, and count as full
        Kind::Button(_) => Some(Rect::new(r.x, r.y + 1, r.w, r.h - 2)),
        // the frame starts in the middle of the caption
        Kind::GroupBox(_) => {
            let top = face.height() / 2;
            Some(Rect::new(r.x, r.y + top, r.w, r.h - top))
        }
        Kind::Panel(p) if p.outer_edge != Edge::None || p.single_border => Some(r),
        Kind::Tabs(t) if !t.hidden => Some(r),
        Kind::Edit(e) if e.borderless => None,
        Kind::Edit(_) | Kind::ComboBox(_) | Kind::ListBox(_) | Kind::ListView(_) => Some(r),
        _ => None,
    }
}

/// The controls of a form with edges to see that are shown together: a list for every page.
fn edges(
    c: &Control,
    at: (i32, i32),
    fonts: &Fonts,
    seen: &mut Vec<(String, Rect)>,
    pages: &mut Vec<Vec<(String, Rect)>>,
) {
    for child in c.children.iter().filter(|ch| ch.visible) {
        let r = Rect::new(at.0 + child.rect.x, at.1 + child.rect.y, child.rect.w, child.rect.h);
        if let Some(rect) = seen_edges(child, r, &child.face(fonts)) {
            seen.push((child.name.clone(), rect));
        }
        if matches!(child.kind, Kind::TabPage(_) | Kind::StackPage) {
            let mut page = Vec::new();
            edges(child, (r.x, r.y), fonts, &mut page, pages);
            pages.push(page);
        } else {
            edges(child, (r.x, r.y), fonts, seen, pages);
        }
    }
}

/// The pairs of edges that are nearly on one line.
fn nearly_aligned(form: &str, seen: &[(String, Rect)], out: &mut Vec<String>) {
    for (i, (a, ra)) in seen.iter().enumerate() {
        for (b, rb) in &seen[i + 1..] {
            let below = !overlap(ra.y, ra.bottom(), rb.y, rb.bottom());
            let beside = !overlap(ra.x, ra.right(), rb.x, rb.right());
            let pairs = [
                (below, "left", ra.x, rb.x),
                (below, "right", ra.right(), rb.right()),
                (beside, "top", ra.y, rb.y),
                (beside, "bottom", ra.bottom(), rb.bottom()),
            ];
            for (_, edge, va, vb) in pairs.into_iter().filter(|p| p.0) {
                if va != vb && (va - vb).abs() < NEARLY {
                    out.push(format!("{form}: {edge} of {a} at {va}, of {b} at {vb}"));
                }
            }
        }
    }
}

/// The controls of one line in the frame `c` whose middles are one to three pixels apart (more
/// than that they are rows of two columns).
fn uneven_rows(form: &str, c: &Control, fonts: &Fonts, out: &mut Vec<String>) {
    let row: Vec<(&str, Rect)> = c
        .children
        .iter()
        .filter(|ch| ch.visible)
        .filter_map(|ch| {
            let ink = label_ink(ch, ch.rect, &ch.face(fonts));
            let one_line = match &ch.kind {
                Kind::Label(l) => !l.caption.is_empty() && !l.word_wrap,
                Kind::CheckBox(_) | Kind::RadioButton(_) => true,
                Kind::Button(_) | Kind::ComboBox(_) | Kind::Edit(_) => ink.h <= 25,
                _ => false,
            };
            one_line.then_some((ch.name.as_str(), ink))
        })
        .collect();
    for (i, (a, ra)) in row.iter().enumerate() {
        for (b, rb) in &row[i + 1..] {
            // twice the distance of the middles
            let d = (2 * ra.y + ra.h - 2 * rb.y - rb.h).abs();
            if !overlap(ra.x, ra.right(), rb.x, rb.right()) && (2..=6).contains(&d) {
                out.push(format!("{form}: {a} and {b} in one row, {} px apart", d as f32 / 2.0));
            }
        }
    }
    for child in c.children.iter().filter(|ch| ch.visible) {
        uneven_rows(form, child, fonts, out);
    }
}

#[test]
fn the_controls_of_every_dialog_stand_on_common_lines() {
    let _lock = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    let fonts = fonts().with_selawik();
    let mut found = Vec::new();
    for lang in Language::ALL {
        i18n::set_language(lang);
        for (name, form) in all_forms(lang, &fonts) {
            let name = format!("{} {name}", lang.code());
            let (mut seen, mut pages) = (Vec::new(), Vec::new());
            edges(&form, (0, 0), &fonts, &mut seen, &mut pages);
            pages.push(seen);
            for page in &pages {
                nearly_aligned(&name, page, &mut found);
            }
            uneven_rows(&name, &form, &fonts, &mut found);
        }
    }
    assert!(found.is_empty(), "{} not in line:\n{}", found.len(), found.join("\n"));
}
