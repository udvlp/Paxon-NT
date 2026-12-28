//! Paxon's menu bar, toolbars and status bar: geometry and painting. What is hot, pressed or open
//! comes from `menu::MenuState`.
//!
//! Sizes are measured on Windows 11 at 96 dpi; the text is the system menu font
//! (`lfMenuFont`, Segoe UI 9).

use std::sync::Arc;

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::Face;
use crate::images::{Assets, ImageList};
use crate::status_mark::StatusMark;
use crate::theme;
use crate::widget::{MenuItem, PopupMenu, Shortcut, Toolbar};
pub use crate::widget::{Pane, Shrink, Truncation};

/// Height of a toolbar row in a dock.
pub const ROW_HEIGHT: i32 = 25;

/// Bars, and the main window around them (`forms::main`: docks, splitters, status
/// bar): the colour of all windows.
pub const TOOLBAR_COLOR: Rgb = color::FORM;
/// Separators (measured).
const SEPARATOR: Rgb = Rgb::hex(0xBDBDBD);
/// Popup menus: the window colour blended with the button face colour.
const POPUP_COLOR: Rgb = Rgb::hex(0xFDFDFD);
/// Frame of popup menus (measured).
const POPUP_FRAME: Rgb = Rgb::hex(0x808080);
/// Text of disabled menu items (measured).
const POPUP_DISABLED_TEXT: Rgb = Rgb::hex(0x999999);
/// Status bar panes (measured).
const STATUS_PANE: Rgb = Rgb::hex(0xDFDFDF);

// Colours of hot, pressed and disabled items, mixed from the Windows 11 system colours.
/// Hot: 30 % highlight colour on the window colour.
const HOT_FACE: Rgb = Rgb::hex(0xB3D7F3);
/// Pressed: 50 % highlight colour on the window colour.
const PRESSED_FACE: Rgb = Rgb::hex(0x80BCEB);
/// Disabled text on a bar: 90 % button shadow colour on the window colour.
const BAR_DISABLED_TEXT: Rgb = Rgb::hex(0xAAAAAA);

/// Space before the first and after the last item of a bar.
const BAR_MARGIN: i32 = 2;
const SEPARATOR_WIDTH: i32 = 6;
/// The height of a caption as `DrawText` measures it in the menu font: rows of text-only bars
/// are 25 px high (6 + text height, plus the bar margins).
const BAR_TEXT_HEIGHT: i32 = ROW_HEIGHT - 6 - 2 * BAR_MARGIN;

/// Popup menus: frame to items.
const POPUP_BORDER_X: i32 = 1;
const POPUP_BORDER_Y: i32 = 2;
/// Width of the image strip of a popup.
const POPUP_MARGIN: i32 = 22;
const MENU_ITEM_MARGIN_X: i32 = 1;
const MENU_ITEM_MARGIN_Y: i32 = 3;
const MENU_IMAGE_TEXT_SPACE: i32 = 5;
const MENU_CAPTION_MARGIN: i32 = 3;
const MENU_SEPARATOR_HEIGHT: i32 = 3;
/// `GetSystemMetrics (SM_CXMENUCHECK)` at 96 dpi.
const CX_MENU_CHECK: i32 = 15;

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A button or a submenu: caption (`&` marks the access key), state, shortcut label;
    /// `checked`: drawn selected on a bar, with a check mark in a menu; its image,
    /// if the bar or menu has an image list with its image index.
    Button {
        caption: String,
        enabled: bool,
        shortcut: String,
        submenu: bool,
        name: String,
        checked: bool,
        image: Option<ItemImage>,
        /// A status mark in place of the image ([`MenuItem::mark`]).
        mark: Option<StatusMark>,
        /// At the right end of the line with the items after it ([`MenuItem::right`]).
        right: bool,
    },
    Separator,
}

/// The image of an item and how a bar shows it with the caption.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemImage {
    pub list: Arc<ImageList>,
    pub index: usize,
    /// On a bar, the caption besides the image.
    pub with_text: bool,
    /// The bar shows the caption below the image.
    pub over_text: bool,
}

/// What an item's appearance depends on besides its own properties: the image list of its bar
/// or menu and whether the bar shows captions below the images.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    pub images: Option<Arc<ImageList>>,
    pub over_text: bool,
}

impl View {
    /// The view of a bar: its image list of `assets`.
    pub fn of(bar: &Toolbar, assets: &Assets) -> View {
        View { images: assets.images_of(bar.images.as_deref()), over_text: bar.image_over_text }
    }

    /// The view of a context menu: its image list of `assets`.
    pub fn of_menu(menu: &PopupMenu, assets: &Assets) -> View {
        View { images: assets.images_of(menu.images.as_deref()), over_text: false }
    }
}

/// The visible ones of `items` (of a bar, submenu or context menu) with images from `view`.
pub fn items(items: &[MenuItem], view: &View) -> Vec<Item> {
    items.iter().filter(|c| c.visible).map(|c| item(c, view)).collect()
}

/// The item of `m` with its image from `view`.
pub fn item(m: &MenuItem, view: &View) -> Item {
    if m.separator {
        return Item::Separator;
    }
    let image =
        view.images.as_ref().zip(m.image_index).filter(|(l, i)| l.get(*i as i64).is_some()).map(
            |(list, index)| ItemImage {
                list: list.clone(),
                index,
                with_text: m.image_and_text,
                over_text: view.over_text,
            },
        );
    Item::Button {
        caption: m.caption.clone(),
        enabled: m.enabled,
        shortcut: m.shortcut.map(shortcut_text).unwrap_or_default(),
        submenu: m.submenu.is_some(),
        name: m.name.clone(),
        checked: m.checked,
        image,
        mark: m.mark,
        right: m.right,
    }
}

/// Whether access keys are underlined outside menu mode (as in theme.rs).
fn keyboard_cues() -> bool {
    crate::theme::keyboard_cues()
}

/// A caption at (`x`, `y`), its access key underlined if `underline` (else `DT_HIDEPREFIX`).
fn draw_caption(
    bmp: &mut Bitmap,
    x: i32,
    y: i32,
    caption: &str,
    face: &Face,
    c: Rgb,
    underline: bool,
) {
    let (text, accel) = theme::parse_accel(caption);
    face.draw(bmp, x, y, &text, c);
    if let Some(i) = accel.filter(|_| underline) {
        let before: String = text.chars().take(i).collect();
        if let Some(ch) = text.chars().nth(i) {
            let ux = x + face.text_width(&before);
            bmp.hline(
                ux,
                ux + face.text_width(ch.encode_utf8(&mut [0; 4])),
                y + face.ascent() + 1,
                c,
            );
        }
    }
}

/// Frame, body and text colour of an item; `None`: not drawn.
type Colors = (Option<Rgb>, Option<Rgb>, Rgb);

/// How an item is highlighted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Highlight {
    None,
    /// As under the mouse (also an enabled item selected with the keyboard).
    Hot,
    /// A disabled item selected with the keyboard.
    Keyboard,
}

impl Highlight {
    /// The highlight of an item under the mouse (`is_hot`) or selected with the keyboard;
    /// disabled items only show the keyboard selection.
    fn of(enabled: bool, is_hot: bool, keyboard_hot: bool) -> Highlight {
        match (is_hot || keyboard_hot, enabled) {
            (false, _) => Highlight::None,
            (true, true) => Highlight::Hot,
            (true, false) if is_hot => Highlight::None,
            (true, false) => Highlight::Keyboard,
        }
    }

    fn any(self) -> bool {
        self != Highlight::None
    }
}

/// The state of a bar button as painted.
#[derive(Debug, Clone, Copy)]
struct ItemState {
    enabled: bool,
    /// Its popup is open.
    popup_parent: bool,
    pushed: bool,
    checked: bool,
    highlight: Highlight,
}

/// Checked: 10 % highlight colour on half button face, half window colour.
const SELECTED_FACE: Rgb = Rgb::hex(0xDEEAF4);

/// Colours of bar buttons, checked or not.
fn checked_button_colors(st: ItemState) -> Colors {
    let hl = Some(color::HIGHLIGHT);
    if !st.enabled {
        match st.highlight {
            Highlight::Keyboard => (hl, Some(HOT_FACE), BAR_DISABLED_TEXT),
            _ => (None, None, BAR_DISABLED_TEXT),
        }
    } else if st.popup_parent {
        (Some(POPUP_FRAME), Some(TOOLBAR_COLOR), color::BTN_TEXT)
    } else if st.pushed || (st.checked && st.highlight.any()) {
        (hl, Some(PRESSED_FACE), color::HIGHLIGHT_TEXT)
    } else if st.checked {
        (hl, Some(SELECTED_FACE), color::BTN_TEXT)
    } else if st.highlight.any() {
        (hl, Some(HOT_FACE), color::BTN_TEXT)
    } else {
        (None, None, color::BTN_TEXT)
    }
}

/// Colours of the entries of popup menus.
fn menu_colors(enabled: bool, highlight: Highlight) -> Colors {
    let hl = Some(color::HIGHLIGHT);
    match (enabled, highlight) {
        (true, Highlight::None) => (None, None, color::WINDOW_TEXT),
        (true, _) => (hl, Some(HOT_FACE), color::WINDOW_TEXT),
        (false, Highlight::Keyboard) => (hl, Some(POPUP_COLOR), POPUP_DISABLED_TEXT),
        (false, _) => (None, None, POPUP_DISABLED_TEXT),
    }
}

/// The polyline of the check mark around (`cx`, `cy`), one pixel wide (the
/// last point is not drawn, as with `Polyline`).
fn check_mark(bmp: &mut Bitmap, cx: i32, cy: i32, c: Rgb) {
    const PATTERN: [(i32, i32); 7] =
        [(-3, -1), (-1, 1), (3, -3), (3, -2), (-1, 2), (-3, 0), (-3, -1)];
    for w in PATTERN.windows(2) {
        let ((x0, y0), (x1, y1)) = ((cx + w[0].0, cy + w[0].1), (cx + w[1].0, cy + w[1].1));
        let n = (x1 - x0).abs().max((y1 - y0).abs());
        for k in 0..n {
            bmp.set(x0 + (x1 - x0) * k / n, y0 + (y1 - y0) * k / n, c);
        }
    }
}

/// A frame and the body inside it, each if given.
fn frame_and_fill(bmp: &mut Bitmap, r: Rect, frame: Option<Rgb>, body: Option<Rgb>) {
    if let Some(c) = frame {
        bmp.frame(r, c);
    }
    if let Some(c) = body {
        bmp.fill_rect(r.inflate(-1, -1), c);
    }
}

/// The label of a shortcut in a menu (English key names).
pub fn shortcut_text(sc: Shortcut) -> String {
    let key = (sc.key & 0xFF) as u8;
    let name = match key {
        0x08 => "BkSp".to_string(),
        0x09 => "Tab".to_string(),
        0x0D => "Enter".to_string(),
        0x1B => "Esc".to_string(),
        0x20 => "Space".to_string(),
        0x21 => "PgUp".to_string(),
        0x22 => "PgDn".to_string(),
        0x23 => "End".to_string(),
        0x24 => "Home".to_string(),
        0x25 => "Left".to_string(),
        0x26 => "Up".to_string(),
        0x27 => "Right".to_string(),
        0x28 => "Down".to_string(),
        0x2D => "Ins".to_string(),
        0x2E => "Del".to_string(),
        b'0'..=b'9' | b'A'..=b'Z' => (key as char).to_string(),
        0x70..=0x87 => format!("F{}", key - 0x6F),
        _ => return String::new(),
    };
    let mut s = String::new();
    if sc.mods.shift {
        s += "Shift+";
    }
    if sc.mods.ctrl {
        s += "Ctrl+";
    }
    if sc.mods.alt {
        s += "Alt+";
    }
    s + &name
}

/// The caption of a bar button, without a trailing "..." or ':'.
fn bar_caption(caption: &str) -> &str {
    caption.strip_suffix("...").or_else(|| caption.strip_suffix(':')).unwrap_or(caption)
}

/// Whether a bar item shows text: a caption, and no image or one shown with text.
fn text_shown(caption: &str, image: Option<&ItemImage>) -> bool {
    !caption.is_empty() && image.is_none_or(|i| i.over_text || i.with_text)
}

/// Width and height of an item on a bar.
fn measure(item: &Item, face: &Face) -> (i32, i32) {
    let Item::Button { caption, image, mark, .. } = item else {
        return (SEPARATOR_WIDTH, SEPARATOR_WIDTH);
    };
    if let Some(m) = mark {
        // as high as a caption: the symbol fits the line of a menu bar
        return (m.width(mark_caption_width(caption, face)), 6 + BAR_TEXT_HEIGHT);
    }
    let (mut x, mut y) = (6, 6);
    let with_text = text_shown(caption, image.as_ref());
    if with_text {
        x += theme::caption_width(bar_caption(caption), face) + 4;
        y += BAR_TEXT_HEIGHT;
    }
    if let Some(i) = image {
        let (w, h) = (i.list.width, i.list.height);
        if i.over_text {
            y += h;
            x = x.max(w + 7);
        } else {
            x += w + 1 + if with_text { BESIDE_PAD } else { 0 };
            y = y.max(h + 6);
        }
    }
    (x, y)
}

/// The width of the caption of an item with a status mark; 0 without one.
fn mark_caption_width(caption: &str, face: &Face) -> i32 {
    if caption.is_empty() { 0 } else { theme::caption_width(bar_caption(caption), face) }
}

/// More room right of a caption beside an image than left of it: text that ends at the frame
/// looks closer to it than an image that starts there.
const BESIDE_PAD: i32 = 1;

/// Room between two neighbouring buttons with images on a line, so that their frames do not
/// touch (menu bars, without images, keep their items side by side).
const BUTTON_GAP: i32 = 1;

/// The room in front of item `i` on a line it does not start.
fn gap_before(items: &[Item], i: usize) -> i32 {
    let image = |k: usize| matches!(items[k], Item::Button { image: Some(_), .. });
    if i > 0 && image(i - 1) && image(i) { BUTTON_GAP } else { 0 }
}

/// Width of the chevron button at the end of a bar whose items do not all fit.
pub const CHEVRON_SIZE: i32 = 13;

/// The items of a bar arranged for a length (`CalculateLayout`), in client coordinates
/// (inside the bar's frame).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Lines {
    /// Position along the line and length of each item (0 for a separator that starts a
    /// wrapped line).
    pos: Vec<i32>,
    along: Vec<i32>,
    /// The line of each item.
    line: Vec<usize>,
    /// Thickness of each line.
    thickness: Vec<i32>,
    /// The items before this index are shown, the others are behind the chevron.
    displayable: usize,
    chevron: bool,
}

impl Lines {
    /// Wrapping onto further lines or cutting off for the chevron at `interior` (`None`: no
    /// limit). A line is as thick as its highest item, at least a row of text.
    fn new(items: &[Item], face: &Face, interior: Option<i32>, shrink: Shrink) -> Lines {
        let interior = interior.unwrap_or(i32::MAX / 2);
        let wrap = shrink == Shrink::Wrap;
        let sizes: Vec<(i32, i32)> = items.iter().map(|i| measure(i, face)).collect();
        // the items at the right end: from the first one so marked
        let right = items.iter().position(|i| matches!(i, Item::Button { right: true, .. }));
        let right_w = right.map_or(0, |r| {
            (r..items.len())
                .map(|i| sizes[i].0 + if i > r { gap_before(items, i) } else { 0 })
                .sum()
        });
        let mut l = Lines { displayable: items.len(), ..Lines::default() };
        let mut p = 0;
        // whether the line has an item yet (a separator starting a wrapped line takes no room,
        // so `p` alone does not tell)
        let mut started = false;
        for (i, item) in items.iter().enumerate() {
            let mut along = sizes[i].0;
            let gap = gap_before(items, i);
            // the right ones at the end of the line they fit on
            if right == Some(i) && interior < i32::MAX / 2 && p + right_w <= interior {
                p = interior - right_w;
            }
            if wrap && p > 0 && p + gap + along > interior {
                started = false;
                p = 0;
            }
            if started {
                p += gap;
            } else {
                started = true;
                l.thickness.push(0);
                // separators at the start of a wrapped line take no room
                if wrap && *item == Item::Separator && l.thickness.len() > 1 {
                    along = 0;
                }
            }
            l.pos.push(p);
            l.along.push(along);
            l.line.push(l.thickness.len() - 1);
            p += along;
        }
        if !wrap && !items.is_empty() && p > interior {
            l.chevron = true;
            let fits = |i: usize| l.pos[i] + l.along[i] <= interior - CHEVRON_SIZE;
            l.displayable = (0..items.len()).find(|&i| !fits(i)).unwrap_or(items.len());
            while l.displayable > 0 && items[l.displayable - 1] == Item::Separator {
                l.displayable -= 1;
            }
        }
        for i in 0..l.displayable {
            if items[i] != Item::Separator {
                let t = &mut l.thickness[l.line[i]];
                *t = (*t).max(sizes[i].1);
            }
        }
        for t in &mut l.thickness {
            *t = (*t).max(ROW_HEIGHT - 2 * BAR_MARGIN);
        }
        l
    }

    /// The lines that show items.
    fn shown_lines(&self) -> usize {
        if self.displayable == 0 { 0 } else { self.line[self.displayable - 1] + 1 }
    }

    /// Length and thickness of the content.
    fn extent(&self) -> (i32, i32) {
        let along = (0..self.displayable).map(|i| self.pos[i] + self.along[i]).max().unwrap_or(0);
        let across = self.thickness[..self.shown_lines()].iter().sum::<i32>();
        let along = along + if self.chevron { CHEVRON_SIZE } else { 0 };
        (along, across.max(ROW_HEIGHT - 2 * BAR_MARGIN))
    }
}

/// Where a bar's items are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BarLayout {
    /// Each item's rectangle; empty for the items behind the chevron and for a separator at
    /// the start of a wrapped line.
    pub rects: Vec<Rect>,
    /// The chevron button; empty when all items fit.
    pub chevron: Rect,
    /// The items behind the chevron (indices into the items).
    pub hidden: Vec<usize>,
}

/// The layout of a bar's items in its rectangle `r`: one line, or several for a wrapping bar,
/// as thick as their highest item; a single line fills the bar. Items of a bar with a
/// chevron that do not fit are left out.
pub fn bar_layout(r: Rect, items: &[Item], face: &Face, shrink: Shrink) -> BarLayout {
    let (cx, cy) = (r.x + BAR_MARGIN, r.y + BAR_MARGIN);
    let (cw, ch) = (r.w - 2 * BAR_MARGIN, r.h - 2 * BAR_MARGIN);
    let l = Lines::new(items, face, Some(cw.max(1)), shrink);
    let single = shrink != Shrink::Wrap && l.thickness.len() == 1;
    let tops: Vec<i32> = l
        .thickness
        .iter()
        .scan(0, |top, t| {
            let y = *top;
            *top += t;
            Some(y)
        })
        .collect();
    let rects = (0..items.len())
        .map(|i| {
            if i >= l.displayable || l.along[i] == 0 {
                return Rect::default();
            }
            let line = l.line[i];
            let h = if single { ch.max(l.thickness[line]) } else { l.thickness[line] };
            Rect::new(cx + l.pos[i], cy + tops[line], l.along[i], h)
        })
        .collect();
    let chevron = if l.chevron {
        Rect::new(cx + cw - CHEVRON_SIZE, cy, CHEVRON_SIZE, ch)
    } else {
        Rect::default()
    };
    BarLayout { rects, chevron, hidden: (l.displayable..items.len()).collect() }
}

/// The rectangles of a bar's items (buttons inset from the bar's row); see `bar_layout`.
pub fn item_rects(r: Rect, items: &[Item], face: &Face, shrink: Shrink) -> Vec<Rect> {
    bar_layout(r, items, face, shrink).rects
}

/// Width of a bar that is not stretched, all items on one line.
pub fn bar_width(items: &[Item], face: &Face) -> i32 {
    let gaps = (0..items.len()).map(|i| gap_before(items, i)).sum::<i32>();
    2 * BAR_MARGIN + gaps + items.iter().map(|i| measure(i, face).0).sum::<i32>()
}

/// Height of a bar with all items on one line: its highest button and the frame, at least a
/// row of text.
pub fn bar_height(items: &[Item], face: &Face) -> i32 {
    bar_size(None, items, face, Shrink::Chevron).1
}

/// Width and height of a bar (frame included) of outer length `w` (`None`: unlimited).
pub fn bar_size(w: Option<i32>, items: &[Item], face: &Face, shrink: Shrink) -> (i32, i32) {
    if items.is_empty() {
        return (2 * BAR_MARGIN, ROW_HEIGHT);
    }
    let interior = w.map(|w| (w - 2 * BAR_MARGIN).max(1));
    let (along, across) = Lines::new(items, face, interior, shrink).extent();
    (along + 2 * BAR_MARGIN, across + 2 * BAR_MARGIN)
}

/// The least length of a bar: its widest item if it wraps, else the chevron.
fn min_length(items: &[Item], face: &Face, shrink: Shrink) -> i32 {
    let inner = match shrink {
        Shrink::Wrap => items.iter().map(|i| measure(i, face).0).max().unwrap_or(0),
        Shrink::Chevron => CHEVRON_SIZE,
    };
    inner + 2 * BAR_MARGIN
}

/// The rectangles of a dock's bars in its coordinates and the dock's height
/// (`TToolbarDock.ArrangeElements`). The bars lie in rows by their `row`; in a row they are
/// packed from the left in their order, each as long as its items, shortened where the
/// following ones would not fit with their least length; a stretched one (the menu bar) takes
/// the rest of its row. A row is as high as its highest bar at that length, so it grows when a
/// bar wraps.
pub fn dock_layout(dock_w: i32, bars: &[(&Toolbar, &[Item])], face: &Face) -> (Vec<Rect>, i32) {
    let mut rows: Vec<i32> = bars.iter().map(|(b, _)| b.row).collect();
    rows.sort_unstable();
    rows.dedup();
    let mut rects = vec![Rect::default(); bars.len()];
    let mut across = 0;
    for row in rows {
        let members: Vec<usize> = (0..bars.len()).filter(|&i| bars[i].0.row == row).collect();
        let natural: Vec<i32> = members.iter().map(|&i| bar_width(bars[i].1, face)).collect();
        let least: Vec<i32> = members
            .iter()
            .zip(&natural)
            .map(|(&i, &n)| min_length(bars[i].1, face, bars[i].0.shrink).min(n))
            .collect();
        let mut pos = vec![0; members.len()];
        let mut len = natural.clone();
        let mut p = 0;
        for k in 0..members.len() {
            p = p.max(bars[members[k]].0.left);
            pos[k] = p;
            let room = dock_w - p - least[k + 1..].iter().sum::<i32>();
            if len[k] > room {
                len[k] = room.max(least[k]);
            }
            p += len[k];
        }
        if let Some(k) = members.iter().position(|&i| bars[i].0.stretch) {
            let extra = dock_w - p;
            if extra > 0 {
                len[k] += extra;
                for q in &mut pos[k + 1..] {
                    *q += extra;
                }
            }
        }
        let thickness = members
            .iter()
            .zip(&len)
            .map(|(&i, &l)| bar_size(Some(l), bars[i].1, face, bars[i].0.shrink).1)
            .max()
            .unwrap_or(0);
        for (k, &i) in members.iter().enumerate() {
            rects[i] = Rect::new(pos[k], across, len[k], thickness);
        }
        across += thickness;
    }
    (rects, across)
}

/// Whether a bar shows images (its rows then take their height from the items).
pub fn has_images(items: &[Item]) -> bool {
    items.iter().any(|i| matches!(i, Item::Button { image: Some(_), .. }))
}

/// How `image_effect` changes the pixels an image covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect {
    /// The image mixed with the window colour (normal items).
    Highlight,
    /// The background darkened by the image's brightness (disabled images).
    Shadow,
}

/// The image at (`x`, `y`) over what is drawn there; pixels where the image
/// does not change the background stay.
fn image_effect(bmp: &mut Bitmap, x: i32, y: i32, g: &crate::glyph::Glyph, effect: Effect) {
    for gy in 0..g.height {
        for gx in 0..g.width {
            let (px, py) = (x + gx, y + gy);
            let (Some(c), Some(bg)) = (g.pixel(gx, gy), bmp.get(px, py)) else { continue };
            if c == bg {
                continue;
            }
            bmp.set(px, py, effect.colour(c, bg));
        }
    }
}

impl Effect {
    /// The colour of an image's pixel `c` drawn over `bg`.
    fn colour(self, c: Rgb, bg: Rgb) -> Rgb {
        match self {
            Effect::Highlight => {
                let w = color::WINDOW;
                let mix = |s: u8, w: u8| ((s as u32 * 178 + w as u32 * 77) >> 8) as u8;
                Rgb::new(mix(c.r(), w.r()), mix(c.g(), w.g()), mix(c.b(), w.b()))
            }
            Effect::Shadow => {
                let f = ((c.r() as u32 * 77 + c.g() as u32 * 150 + c.b() as u32 * 29) >> 8) / 3
                    + (255 - 255 / 3);
                let dark = |d: u8| ((d as u32 * f) >> 8) as u8;
                Rgb::new(dark(bg.r()), dark(bg.g()), dark(bg.b()))
            }
        }
    }
}

/// An item's image with its top left corner at (`x`, `y`): a bitmap's lightened, `active`
/// (hot, checked or pressed) as it is; disabled grey. SVG images are always in their full
/// colours (grey when disabled), drawn for the physical pixels they cover, smoothed.
fn draw_item_image(bmp: &mut Bitmap, x: i32, y: i32, img: &ItemImage, enabled: bool, active: bool) {
    if let Some(v) = &img.list.vector {
        let shadow = !enabled;
        v.draw(bmp, x, y, img.index, |c, bg| if shadow { Effect::Shadow.colour(c, bg) } else { c });
        return;
    }
    let effect = if !enabled {
        Some(Effect::Shadow)
    } else if active {
        None
    } else {
        Some(Effect::Highlight)
    };
    let Some(g) = img.list.images.get(img.index) else { return };
    match effect {
        Some(e) => image_effect(bmp, x, y, g, e),
        None => g.draw(bmp, x, y, None),
    }
}

/// The bar's colour with its corner pixels cut, on the dock colour.
fn frame(bmp: &mut Bitmap, r: Rect, fill: Rgb) {
    let (x0, y0, x1, y1) = (r.x + 1, r.y + 1, r.right() - 2, r.bottom() - 2);
    bmp.fill_rect(Rect::new(x0, y0 + 1, x1 - x0 + 1, y1 - y0 - 1), fill);
    bmp.hline(x0 + 1, x1, y0, fill);
    bmp.hline(x0 + 1, x1, y1, fill);
}

/// The state of a bar's items as painted (indices into its items).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BarLook {
    /// Under the mouse.
    pub hot: Option<usize>,
    /// Pressed with the mouse: looks pressed while it is also hot.
    pub pressed: Option<usize>,
    /// Its popup is open.
    pub open: Option<usize>,
    /// Selected with the keyboard in menu mode.
    pub keyboard: Option<usize>,
    /// Access keys underlined although keyboard cues are off (menu mode by keyboard, Alt held).
    pub cues: bool,
    /// How the bar lays out its items when they do not fit.
    pub shrink: Shrink,
    /// The chevron is under the mouse.
    pub chevron_hot: bool,
    /// The chevron's menu is open.
    pub chevron_open: bool,
}

/// The chevron's arrows ('>>'), 8 × 5, the leftmost pixel in the highest bit.
const CHEVRON_PATTERN: [u8; 5] = [0xCC, 0x66, 0x33, 0x66, 0xCC];

/// Paints the chevron button at `r`: framed when hot or open, the arrows in the text colour.
fn paint_chevron(bmp: &mut Bitmap, r: Rect, hot: bool, open: bool) {
    let highlight = if hot || open { Highlight::Hot } else { Highlight::None };
    let (fr, body, text) = checked_button_colors(ItemState {
        enabled: true,
        popup_parent: open,
        pushed: open,
        checked: false,
        highlight,
    });
    frame_and_fill(bmp, r, fr, body);
    let (gx, gy) = ((r.x + r.right() + 1 - 8) / 2, r.y + 4);
    for (dy, bits) in CHEVRON_PATTERN.iter().enumerate() {
        for dx in 0..8 {
            if bits & (0x80 >> dx) != 0 {
                bmp.set(gx + dx, gy + dy as i32, text);
            }
        }
    }
}

/// Paints a bar at `r` with hot, pressed, open and keyboard-selected items.
pub fn paint_bar(
    bmp: &mut Bitmap,
    r: Rect,
    items: &[Item],
    face: &Face,
    menu_bar: bool,
    look: &BarLook,
) {
    if !menu_bar {
        frame(bmp, r, TOOLBAR_COLOR);
    }
    // only the menu bar hides access keys
    let underline = !menu_bar || keyboard_cues() || look.cues;
    let layout = bar_layout(r, items, face, look.shrink);
    if !layout.chevron.is_empty() {
        paint_chevron(bmp, layout.chevron, look.chevron_hot, look.chevron_open);
    }
    for (i, (item, b)) in items.iter().zip(layout.rects).enumerate() {
        if b.is_empty() {
            continue;
        }
        match item {
            Item::Button { caption, enabled, checked, image, mark, .. } => {
                let i = Some(i);
                // the item with an open popup is selected and pressed
                let is_hot = (look.hot == i
                    && (look.pressed.is_none() || look.pressed == i)
                    && look.open.is_none())
                    || look.open == i;
                let pushed = (look.pressed == i && look.hot == i) || look.open == i;
                let highlight = Highlight::of(*enabled, is_hot, look.keyboard == i);
                let (fr, body, text) = checked_button_colors(ItemState {
                    enabled: *enabled,
                    popup_parent: look.open == i,
                    pushed,
                    checked: *checked,
                    highlight,
                });
                frame_and_fill(bmp, b, fr, body);
                // text and image inside the item's margin
                let inner = b.inflate(-2, -2);
                if let Some(m) = mark {
                    let cw = mark_caption_width(caption, face);
                    m.paint(bmp, b, cw, text, body.unwrap_or(TOOLBAR_COLOR));
                    if cw > 0 {
                        let shift = face.height() - BAR_TEXT_HEIGHT;
                        let ty = (inner.y + inner.bottom() - BAR_TEXT_HEIGHT) / 2 - shift;
                        let x = StatusMark::caption_x(b.x);
                        draw_caption(bmp, x, ty, bar_caption(caption), face, text, underline);
                    }
                    continue;
                }
                let caption = bar_caption(caption);
                let with_text = text_shown(caption, image.as_ref());
                let (tw, th) = if with_text {
                    (theme::caption_width(caption, face), BAR_TEXT_HEIGHT)
                } else {
                    (0, 0)
                };
                if with_text {
                    // DrawText's rectangle; our face's cell starts higher by its extra height
                    let shift = face.height() - BAR_TEXT_HEIGHT;
                    let (tx, ty) = match image {
                        Some(img) if img.over_text => {
                            let top = inner.y + img.list.height + 1;
                            ((inner.x + inner.right() - tw) / 2, (top + inner.bottom() - th) / 2)
                        }
                        Some(img) => {
                            let left = inner.x + img.list.width + 3;
                            let right = inner.right() - BESIDE_PAD;
                            ((left + right - tw) / 2, (inner.y + inner.bottom() - th) / 2)
                        }
                        None => (
                            (inner.x + inner.right() - tw) / 2,
                            (inner.y + inner.bottom() - th) / 2,
                        ),
                    };
                    draw_caption(bmp, tx, ty - shift, caption, face, text, underline);
                }
                if let Some(img) = image {
                    let (iw, ih) = (img.list.width, img.list.height);
                    let (ix, iy) = if img.over_text {
                        let top = (inner.y + inner.bottom() - ih - 2 - th) / 2;
                        (inner.x + (inner.w - iw) / 2, top + 1)
                    } else {
                        (inner.x + 1, inner.y + (inner.h - ih) / 2)
                    };
                    let active = *checked || pushed || highlight.any();
                    draw_item_image(bmp, ix, iy, img, *enabled, active);
                }
            }
            Item::Separator => bmp.vline(b.x + b.w / 2, b.y, b.bottom(), SEPARATOR),
        }
    }
}

/// The index of the item of a bar at (`x`, `y`); separators and the chevron do not count.
pub fn item_at(
    r: Rect,
    items: &[Item],
    face: &Face,
    shrink: Shrink,
    x: i32,
    y: i32,
) -> Option<usize> {
    let rects = item_rects(r, items, face, shrink);
    let i = rects.iter().position(|b| b.contains(x, y))?;
    (items[i] != Item::Separator).then_some(i)
}

fn menu_item_height(item: &Item, face: &Face) -> i32 {
    match item {
        Item::Button { .. } => face.height().max(16) + 2 * MENU_ITEM_MARGIN_Y,
        Item::Separator => MENU_SEPARATOR_HEIGHT,
    }
}

/// The frame of a popup beside its entries: wider for the chevron's menu.
fn popup_border_x(chevron: bool) -> i32 {
    if chevron { POPUP_BORDER_X + 1 } else { POPUP_BORDER_X }
}

/// Size of a popup menu, `chevron`: the menu of a chevron.
pub fn popup_size(items: &[Item], face: &Face, chevron: bool) -> (i32, i32) {
    let w = items
        .iter()
        .map(|item| match item {
            Item::Button { caption, shortcut, .. } => {
                let h = menu_item_height(item, face);
                let mut x = theme::caption_width(caption, face)
                    + 2 * MENU_ITEM_MARGIN_X
                    + POPUP_MARGIN
                    + MENU_IMAGE_TEXT_SPACE
                    + 2 * MENU_CAPTION_MARGIN;
                if !shortcut.is_empty() {
                    x += h - 6 + face.text_width(shortcut);
                }
                x + h
            }
            Item::Separator => 0,
        })
        .max()
        .unwrap_or(0)
        .max(40);
    let h: i32 = items.iter().map(|i| menu_item_height(i, face)).sum();
    (w + 2 * popup_border_x(chevron), h + 2 * POPUP_BORDER_Y)
}

/// The rectangles of a popup's entries, `chevron`: the menu of a chevron.
pub fn popup_item_rects(r: Rect, items: &[Item], face: &Face, chevron: bool) -> Vec<Rect> {
    let x = r.x + popup_border_x(chevron);
    let w = r.w - 2 * popup_border_x(chevron);
    let mut y = r.y + POPUP_BORDER_Y;
    items
        .iter()
        .map(|item| {
            let h = menu_item_height(item, face);
            y += h;
            Rect::new(x, y - h, w, h)
        })
        .collect()
}

/// `popup_item_at` for a popup that may be the menu of a chevron.
pub fn popup_item_at(
    r: Rect,
    items: &[Item],
    face: &Face,
    chevron: bool,
    x: i32,
    y: i32,
) -> Option<usize> {
    let rects = popup_item_rects(r, items, face, chevron);
    let i = rects.iter().position(|b| b.contains(x, y))?;
    (items[i] != Item::Separator).then_some(i)
}

/// The state of a popup's entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PopupLook {
    /// The selected entry.
    pub selected: Option<usize>,
    /// Selected with the mouse: disabled entries are then not highlighted.
    pub by_mouse: bool,
    /// Access keys underlined although keyboard cues are off (opened in menu mode).
    pub cues: bool,
    /// The menu of a chevron (a wider frame).
    pub chevron: bool,
}

/// Paints a popup menu with its selected entry; `parent`: the bar button it hangs from
/// (its edge stays open there), an empty rectangle for submenus.
pub fn paint_popup(
    bmp: &mut Bitmap,
    r: Rect,
    items: &[Item],
    face: &Face,
    parent: Rect,
    look: &PopupLook,
) {
    bmp.frame(r, POPUP_FRAME);
    let inner = r.inflate(-1, -1);
    bmp.fill_rect(inner, POPUP_COLOR);
    // Where the popup touches its button, the edge is open.
    if !parent.is_empty() && (parent.bottom() == inner.y || parent.y == inner.bottom()) {
        let left = parent.x.max(inner.x - 1);
        let right = parent.right().min(inner.right() + 1);
        let y = if parent.bottom() == inner.y { parent.bottom() - 1 } else { parent.y };
        bmp.hline(left + 1, right - 1, y, TOOLBAR_COLOR);
    }
    let underline = keyboard_cues() || look.cues;
    let slots = popup_item_rects(r, items, face, look.chevron);
    for (i, (item, slot)) in items.iter().zip(slots).enumerate() {
        let Rect { x, y, w, h } = slot;
        bmp.fill_rect(Rect::new(x, y, POPUP_MARGIN + 2, h), TOOLBAR_COLOR);
        match item {
            Item::Separator => {
                bmp.hline(x + POPUP_MARGIN + 9, x + w, y + h / 2, SEPARATOR);
            }
            Item::Button { caption, enabled, shortcut, submenu, checked, image, .. } => {
                let selected = look.selected == Some(i);
                let highlight =
                    Highlight::of(*enabled, selected && look.by_mouse, selected && !look.by_mouse);
                let (fr, body, c) = menu_colors(*enabled, highlight);
                frame_and_fill(bmp, Rect::new(x + 1, y, w - 2, h), fr, body);
                // checked: a framed box in the image strip with the image or a check mark
                if *checked && *enabled {
                    let (cf, cb, ct) = checked_button_colors(ItemState {
                        enabled: true,
                        popup_parent: false,
                        pushed: false,
                        checked: true,
                        highlight,
                    });
                    frame_and_fill(bmp, Rect::new(x + 2, y + 1, POPUP_MARGIN - 2, h - 2), cf, cb);
                    if image.is_none() {
                        check_mark(bmp, x + h / 2, y + h / 2, ct);
                    }
                }
                // the image in a square as high as the item, inside the item's margins
                if let Some(img) = image {
                    let inner = slot.inflate(-MENU_ITEM_MARGIN_X, -MENU_ITEM_MARGIN_Y);
                    let ix = inner.x + (h - img.list.width) / 2;
                    let iy = inner.y + (inner.h - img.list.height) / 2;
                    draw_item_image(bmp, ix, iy, img, *enabled, *checked || highlight.any());
                }
                let text = slot.inflate(-MENU_ITEM_MARGIN_X, -MENU_ITEM_MARGIN_Y);
                // DT_VCENTER puts the text one pixel higher than our face's cell height
                // suggests (measured: Segoe UI 9 in a 16 px text rect starts 2 px below the item).
                let ty = text.y + (text.h - face.height() - 1).div_euclid(2);
                draw_caption(
                    bmp,
                    text.x + POPUP_MARGIN + MENU_IMAGE_TEXT_SPACE + MENU_CAPTION_MARGIN,
                    ty,
                    caption,
                    face,
                    c,
                    underline,
                );
                if !shortcut.is_empty() {
                    face.draw(
                        bmp,
                        text.right() - text.h - face.text_width(shortcut),
                        ty,
                        shortcut,
                        c,
                    );
                }
                if *submenu {
                    // the triangle (x, y - 3), (x, y + 3), (x + 3, y)
                    let (ax, ay) = (x + w - CX_MENU_CHECK * 2 / 3 - 1, y + h / 2);
                    for k in 0..4 {
                        bmp.vline(ax + k, ay - 3 + k, ay + 4 - k, c);
                    }
                }
            }
        }
    }
}

/// Paints the status bar into `r`: framed panes with 2 px gaps (laid out by
/// [`pane_bounds`](crate::widget::pane_bounds)), a size grip at the right. A caption stays
/// inside its pane, shortened as the pane's [`Truncation`] says. `bg`: the bar's colour (its
/// control's).
pub fn paint_statusbar(bmp: &mut Bitmap, r: Rect, panes: &[Pane], face: &Face, bg: Rgb) {
    bmp.fill_rect(r, bg);
    let top = r.y + 2;
    let h = r.bottom() - top;
    for (p, at) in panes.iter().zip(crate::widget::pane_bounds(panes, r.w)) {
        let Some((left, size)) = at else { continue };
        let pane = Rect::new(r.x + left, top, size - 2, h);
        if p.framed {
            bmp.frame(pane, STATUS_PANE);
        }
        if !p.caption.is_empty() {
            // the text's room: the content without the frame's margins (1 left, 3 right),
            // 1 px less on both sides
            let text = if p.framed {
                Rect::new(pane.x + 2, pane.y, size - 6, pane.h)
            } else {
                Rect::new(pane.x + 1, pane.y, size - 2, pane.h)
            };
            let caption = match p.truncation {
                Truncation::Clip => p.caption.as_str().into(),
                Truncation::End => theme::end_ellipsis(&p.caption, text.w, face),
                Truncation::Path => theme::path_ellipsis(&p.caption, text.w, face),
            };
            let w = theme::caption_width(&caption, face);
            let tx = if p.centered { text.x + (text.w - w) / 2 } else { pane.x + 3 };
            bmp.with_clip(text, |b| {
                theme::draw_caption(
                    b,
                    tx - text.x,
                    (pane.h - face.height()) / 2,
                    &caption,
                    face,
                    color::BTN_TEXT,
                );
            });
        }
    }
    size_grip(bmp, Rect::new(r.right() - r.h, r.y, r.h, r.h), bg);
}

/// The size grip for a square of 15 px or more: three groups of face (`bg`), shadow, shadow
/// and highlight diagonals from the bottom right corner.
fn size_grip(bmp: &mut Bitmap, r: Rect, bg: Rgb) {
    let mut d = 0;
    for _ in 0..3 {
        for c in [bg, color::BTN_SHADOW, color::BTN_SHADOW, color::BTN_HIGHLIGHT] {
            let (mut x, mut y) = (r.right() - 1 - d, r.bottom() - 1);
            while x < r.right() && y > r.bottom() - d - 2 {
                bmp.set(x, y, c);
                x += 1;
                y -= 1;
            }
            d += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glyph::Glyph;

    /// A 2 × 1 image: grey (808080), transparent.
    fn image() -> ItemImage {
        let g = Glyph::masked(
            2,
            1,
            vec![Rgb::hex(0x808080), crate::images::MASK_COLOR],
            crate::images::MASK_COLOR,
        );
        ItemImage {
            list: Arc::new(ImageList { width: 2, height: 1, images: vec![g], vector: None }),
            index: 0,
            with_text: true,
            over_text: false,
        }
    }

    /// The channel bar: the caption beside the image keeps a pixel more from the right frame than
    /// it would centred; a button with the image alone is as wide as before.
    #[test]
    fn a_caption_beside_its_image_has_more_room_at_the_right() {
        let Some(fonts) = crate::console::tests::fonts() else { return };
        let face = fonts.dialog(false);
        let button = |caption: &str| Item::Button {
            caption: caption.into(),
            shortcut: String::new(),
            enabled: true,
            checked: false,
            submenu: false,
            image: Some(image()),
            mark: None,
            name: String::new(),
            right: false,
        };
        let text = theme::caption_width("OE9XFR-10", &face);
        assert_eq!(measure(&button("OE9XFR-10"), &face).0, 2 + 6 + 1 + text + 4 + BESIDE_PAD);
        assert_eq!(measure(&button(""), &face).0, 2 + 6 + 1);
    }

    #[test]
    fn panes_without_frame() {
        let pane = |framed| Pane { size: 30, framed, ..Pane::default() };
        let panes = [pane(true), pane(false)];
        let fonts = crate::font::Fonts::new(None, &[]);
        let face = fonts.dialog(false);
        let mut bmp = Bitmap::new(100, 20, color::BTN_FACE);
        paint_statusbar(&mut bmp, Rect::new(0, 0, 100, 20), &panes, &face, color::BTN_FACE);
        assert_eq!(bmp.get(0, 10), Some(STATUS_PANE));
        assert_eq!(bmp.get(30, 10), Some(color::BTN_FACE));
    }

    /// Space left over goes to the stretching pane up to its `max_size`; panes beyond the
    /// right edge have none.
    #[test]
    fn pane_bounds_stretch_and_hide() {
        let panes = [
            Pane { size: 102, ..Pane::default() },
            Pane { size: 135, stretch: 1, max_size: 270, ..Pane::default() },
            Pane { size: 70, ..Pane::default() },
        ];
        let b = crate::widget::pane_bounds;
        assert_eq!(b(&panes, 400), [Some((0, 102)), Some((102, 228)), Some((330, 70))]);
        assert_eq!(b(&panes, 600), [Some((0, 102)), Some((102, 270)), Some((372, 70))]);
        assert_eq!(b(&panes, 300), [Some((0, 102)), Some((102, 135)), Some((237, 70))]);
        assert_eq!(b(&panes, 200), [Some((0, 102)), Some((102, 135)), None]);
    }

    /// A caption wider than its pane stays inside it and does not run into the next pane.
    #[test]
    fn captions_stay_in_their_pane() {
        let Some(fonts) = crate::console::tests::fonts() else { return };
        let face = fonts.dialog(false);
        let long = Pane { size: 40, caption: "WWWWWWWWWWWW".into(), ..Pane::default() };
        let panes = [long, Pane { size: 40, ..Pane::default() }];
        let mut bmp = Bitmap::new(100, 20, color::BTN_FACE);
        paint_statusbar(&mut bmp, Rect::new(0, 0, 100, 20), &panes, &face, color::BTN_FACE);
        // from the text's right edge (40 - 4) on: face and frames only
        for x in 36..80 {
            for y in 0..20 {
                let c = bmp.get(x, y);
                assert!(c == Some(color::BTN_FACE) || c == Some(STATUS_PANE), "{x},{y}: {c:?}");
            }
        }
        // the text itself is drawn (smoothed glyphs may not reach the text colour itself)
        let text = |c: Option<_>| c != Some(color::BTN_FACE) && c != Some(STATUS_PANE);
        assert!((3..36).any(|x| (0..20).any(|y| text(bmp.get(x, y)))));
    }

    /// `DT_PATH_ELLIPSIS` as Windows draws it: "..." before the last backslash, the part from
    /// there on whole; a text without a backslash stays as it is.
    #[test]
    fn path_ellipsis_like_windows() {
        let Some(fonts) = crate::console::tests::fonts() else { return };
        let face = fonts.dialog(false);
        let file = "Paxon-4.0.4018-windows-x64-setup.exe (4.6k)";
        assert_eq!(theme::path_ellipsis(file, 60, &face), file);
        let path = r"C:\Daten\Funk\Paxon\Archiv\bild.jpg (9k)";
        assert_eq!(theme::path_ellipsis(path, 300, &face), path);
        assert_eq!(theme::path_ellipsis(path, 60, &face), r"...\bild.jpg (9k)");
        let cut = theme::path_ellipsis(path, 128, &face);
        assert!(cut.starts_with(r"C:\Daten") && cut.ends_with(r"...\bild.jpg (9k)"), "{cut}");
        assert!(face.text_width(&cut) <= 128);
    }

    fn drawn(enabled: bool, checked: bool, pushed: bool, hover: bool) -> Vec<Option<Rgb>> {
        let mut bmp = Bitmap::new(4, 3, TOOLBAR_COLOR);
        draw_item_image(&mut bmp, 1, 1, &image(), enabled, checked || pushed || hover);
        (0..3).flat_map(|y| (0..4).map(move |x| (x, y))).map(|(x, y)| bmp.get(x, y)).collect()
    }

    #[test]
    fn item_images_by_state() {
        let bg = Some(TOOLBAR_COLOR);
        // normal: mixed with the window colour, (128 * 178 + 255 * 77) >> 8 = 165
        let normal = drawn(true, false, false, false);
        assert_eq!(normal[5], Some(Rgb::hex(0xA5A5A5)));
        assert_eq!(normal.iter().filter(|c| **c != bg).count(), 1);
        // disabled: the background darkened, f = 128 / 3 + 170 = 212, 232 * 212 >> 8 = 192
        assert_eq!(drawn(false, false, false, false)[5], Some(Rgb::hex(0xC0C0C0)));
        // checked: as it is
        assert_eq!(drawn(true, true, false, false)[5], Some(Rgb::hex(0x808080)));
        // hot: as it is, in place, without a shadow
        let hot = drawn(true, false, false, true);
        assert_eq!(hot[5], Some(Rgb::hex(0x808080)));
        assert_eq!(hot.iter().filter(|c| **c != bg).count(), 1);
    }

    #[test]
    fn svg_images_in_full_colour_unless_disabled() {
        let svg: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="1"
            viewBox="0 0 2 1"><rect width="1" height="1" fill="#808080"/></svg>"##;
        let img =
            ItemImage { list: Arc::new(ImageList::from_svg(2, 1, &[svg]).unwrap()), ..image() };
        let at = |enabled, active| {
            let mut bmp = Bitmap::new(4, 3, TOOLBAR_COLOR);
            draw_item_image(&mut bmp, 1, 1, &img, enabled, active);
            (bmp.get(1, 1), bmp.get(2, 1))
        };
        // not hot: as it is, not lightened
        assert_eq!(at(true, false), (Some(Rgb::hex(0x808080)), Some(TOOLBAR_COLOR)));
        assert_eq!(at(true, true), (Some(Rgb::hex(0x808080)), Some(TOOLBAR_COLOR)));
        // disabled: the background darkened, as a bitmap's
        assert_eq!(at(false, false).0, Some(Rgb::hex(0xC0C0C0)));
    }
}
