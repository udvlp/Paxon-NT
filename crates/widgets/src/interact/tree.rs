//! The control tree as input sees it: classes of controls (buttons, edits, what takes the
//! focus or text), check boxes and radio buttons, paths, hit testing, the tab order and access
//! keys.

use crate::bitmap::Rect;
use crate::font::Fonts;
use crate::form::{Control, ControlId};
use crate::input::{Event, Source};
use crate::theme;
use crate::widget::{CheckState, DialogResult, Kind};

use super::Path;

// Classes ----------------------------------------------------------------------------------------

pub(super) fn is_button(k: &Kind) -> bool {
    matches!(k, Kind::Button(_) | Kind::ColorButton)
}

pub(super) fn is_radio(k: &Kind) -> bool {
    matches!(k, Kind::RadioButton(_))
}

/// Buttons, check boxes and radio buttons: clicked by the mouse, Space and access keys.
pub(super) fn is_clickable(k: &Kind) -> bool {
    is_button(k) || matches!(k, Kind::CheckBox(_) | Kind::RadioButton(_))
}

/// Controls that show the standard edit context menu when they have no menu of their own (an
/// input line has none).
pub(super) fn has_edit_menu(k: &Kind) -> bool {
    matches!(k, Kind::Edit(e) if e.rich_text.is_none())
}

pub(super) fn is_edit(k: &Kind) -> bool {
    matches!(k, Kind::Edit(_))
}

/// Controls with their own input model; they get input through the dispatch points.
pub(super) fn has_model(k: &Kind) -> bool {
    takes_text(k) || matches!(k, Kind::Dock(_))
}

/// Controls that take typed text, so plain letters are no access keys while they have the
/// focus: edits, memos, combo boxes, lists (incremental search) and consoles.
pub(super) fn takes_text(k: &Kind) -> bool {
    matches!(
        k,
        Kind::Edit(_)
            | Kind::InputLine(_)
            | Kind::ComboBox(_)
            | Kind::ListBox(_)
            | Kind::ListView(_)
            | Kind::Console(_)
    )
}

/// Controls that take the focus when clicked or tabbed to (arrow buttons do not).
pub(super) fn takes_focus(k: &Kind) -> bool {
    is_clickable(k) || takes_text(k) || matches!(k, Kind::Tabs(_))
}

/// Whether Tab stops at a control that does not say (consoles do not).
fn default_tab_stop(k: &Kind) -> bool {
    takes_focus(k) && !matches!(k, Kind::Console(_))
}

pub(super) fn dialog_result(c: &Control) -> Option<DialogResult> {
    match &c.kind {
        Kind::Button(b) if b.dialog_result != DialogResult::None => Some(b.dialog_result),
        _ => None,
    }
}

// Check boxes and radio buttons ------------------------------------------------------------------

fn is_checked(c: &Control) -> bool {
    match &c.kind {
        Kind::CheckBox(cb) => cb.state == CheckState::Checked,
        Kind::RadioButton(r) => r.checked,
        _ => false,
    }
}

/// A check box: unchecked → grayed (if allowed) → checked → unchecked.
pub(super) fn toggle(c: &mut Control) {
    if let Kind::CheckBox(cb) = &mut c.kind {
        cb.state = match cb.state {
            CheckState::Unchecked if cb.allow_grayed => CheckState::Grayed,
            CheckState::Unchecked | CheckState::Grayed => CheckState::Checked,
            CheckState::Checked => CheckState::Unchecked,
        };
    }
}

/// Checks the radio button at `path` and unchecks its siblings; events only on a change.
pub(super) fn check_radio(root: &mut Control, path: &[usize]) -> Vec<Event> {
    let Some((&me, parent_path)) = path.split_last() else { return Vec::new() };
    let Some(parent) = node_mut(root, parent_path) else { return Vec::new() };
    if is_checked(&parent.children[me]) {
        return Vec::new();
    }
    for (i, s) in parent.children.iter_mut().enumerate() {
        if let Kind::RadioButton(r) = &mut s.kind {
            r.checked = i == me;
        }
    }
    let name = Source::of(&parent.children[me]);
    vec![Event::Click(name.clone()), Event::Change(name)]
}

// Tree, hit testing and tab order ----------------------------------------------------------------

pub(super) fn node<'a>(root: &'a Control, path: &[usize]) -> Option<&'a Control> {
    path.iter().try_fold(root, |c, &i| c.children.get(i))
}

pub(super) fn node_mut<'a>(root: &'a mut Control, path: &[usize]) -> Option<&'a mut Control> {
    path.iter().try_fold(root, |c, &i| c.children.get_mut(i))
}

/// The path of the control `id`, if it is in the tree.
pub(super) fn path_of(root: &Control, id: Option<ControlId>) -> Option<Path> {
    fn walk(c: &Control, id: ControlId, path: &mut Path) -> bool {
        if c.id() == id {
            return true;
        }
        for (i, ch) in c.children.iter().enumerate() {
            path.push(i);
            if walk(ch, id, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut path = Vec::new();
    walk(root, id?, &mut path).then_some(path)
}

/// The identity of the control at `path`.
pub(super) fn id_at(root: &Control, path: &[usize]) -> Option<ControlId> {
    node(root, path).map(Control::id)
}

/// The path of the control `name` (case-insensitive).
pub fn find_path(c: &Control, name: &str) -> Option<Path> {
    if c.name == name {
        return Some(Vec::new());
    }
    c.children.iter().enumerate().find_map(|(i, ch)| {
        let mut p = find_path(ch, name)?;
        p.insert(0, i);
        Some(p)
    })
}

/// The first shown control that satisfies `pred`, depth-first.
pub(super) fn find_shown(c: &Control, pred: &impl Fn(&Control) -> bool) -> Option<Path> {
    if pred(c) {
        return Some(Vec::new());
    }
    shown(c).into_iter().find_map(|i| {
        let mut p = find_shown(&c.children[i], pred)?;
        p.insert(0, i);
        Some(p)
    })
}

/// Where the control's own coordinates start in the form (forms paint at 0, 0). A path that
/// leads out of the tree (its control was removed) ends at the last control it reaches.
pub fn origin(root: &Control, path: &[usize]) -> (i32, i32) {
    let (mut x, mut y) = if root.is_window() { (0, 0) } else { (root.rect.x, root.rect.y) };
    let mut c = root;
    for &i in path {
        let Some(child) = c.children.get(i) else { break };
        c = child;
        (x, y) = (x + c.rect.x, y + c.rect.y);
    }
    (x, y)
}

/// The children on screen: the visible ones; of a tab control or stack the page shown.
fn shown(c: &Control) -> Vec<usize> {
    if matches!(c.kind, Kind::Tabs(_)) {
        return c.active_page().into_iter().collect();
    }
    if let Kind::Stack(st) = &c.kind {
        let index = st.page_index;
        return (index < c.children.len()).then_some(index).into_iter().collect();
    }
    (0..c.children.len()).filter(|&i| c.children[i].visible).collect()
}

/// Whether every control on the path is shown and enabled.
pub(super) fn is_shown(root: &Control, path: &[usize]) -> bool {
    let mut c = root;
    for &i in path {
        if !shown(c).contains(&i) {
            return false;
        }
        c = &c.children[i];
        if !c.enabled {
            return false;
        }
    }
    true
}

/// How far the mouse moves before a console's hint goes and starts again
/// (`TConsole.MouseMove`).
const CONSOLE_HINT_MOVE: i32 = 4;

/// The hint of a console with hint handlers under the mouse (`OnHint`): over the gutter when
/// the line was written (`Buffer::gutter_hint`), over the text for the word there
/// (`Buffer::text_hint`), empty elsewhere. The console is one hint control: its hint starts
/// again only after the mouse has moved 4 pixels, whatever line or word it is over.
pub(super) fn console_hint(
    root: &Control,
    fonts: &Fonts,
    x: i32,
    y: i32,
) -> Option<crate::hint::Target> {
    let path = hit_test(root, x, y)?;
    let c = node(root, &path).filter(|c| matches!(c.kind, Kind::Console(_)))?;
    let buf = c.console().filter(|b| b.gutter_hint.is_some() || b.text_hint.is_some())?;
    let (ox, oy) = origin(root, &path);
    let view = c.console_view(fonts);
    let (lx, ly) = (x - ox, y - oy);
    let text = match buf.gutter_hint_at(&view, lx, ly) {
        Some((_, text)) => text,
        None => buf.text_hint_at(&view, lx, ly).map(|(.., text)| text).unwrap_or_default(),
    };
    Some(crate::hint::Target {
        key: format!("{path:?}/console"),
        text,
        rect: Rect::new(ox, oy, c.rect.w, c.rect.h),
        moves: Some(CONSOLE_HINT_MOVE),
    })
}

/// The hint of a list view's cell under (`x`, `y`) whose text is cut off: the whole text (as
/// Windows shows a truncated item's info tip), whatever the control's own hint.
pub(super) fn list_cell_hint(
    root: &Control,
    fonts: &Fonts,
    x: i32,
    y: i32,
) -> Option<crate::hint::Target> {
    let path = hit_test(root, x, y)?;
    let c = node(root, &path)?;
    let Kind::ListView(lv) = &c.kind else { return None };
    let (ox, oy) = origin(root, &path);
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    let face = c.face(fonts);
    let (text, cell) = crate::lists::listview_clipped_cell_at(
        lv,
        &lv.list,
        r,
        &face,
        &fonts.assets(),
        x - ox,
        y - oy,
    )?;
    Some(crate::hint::Target::new(format!("{path:?}/cell"), text, cell.offset(ox, oy)))
}

/// Which control a hit test finds under a point. Windowed controls lie above graphic ones,
/// later ones above earlier ones, in every policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitPolicy {
    /// Input: the deepest shown, enabled control; disabled controls let the point through to
    /// their parent.
    Input,
    /// The mouse pointer: the deepest shown control, enabled or not (`Hit::enabled` says
    /// whether it and its parents are).
    Cursor,
    /// Hints and drag and drop: the deepest enabled windowed control (`WindowFromPoint` skips
    /// disabled windows), then a graphic control of it, disabled or not.
    Drop,
}

/// What a hit test found: the path of the control, the point in its coordinates, and whether
/// it and all its parents are enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub path: Path,
    pub x: i32,
    pub y: i32,
    pub enabled: bool,
}

/// The control under the point (form coordinates) as `policy` finds it; `None` outside the
/// form.
pub fn hit(root: &Control, x: i32, y: i32, policy: HitPolicy) -> Option<Hit> {
    let (ox, oy) = origin(root, &[]);
    let (x, y) = (x - ox, y - oy);
    if !Rect::new(0, 0, root.rect.w, root.rect.h).contains(x, y) {
        return None;
    }
    let mut hit = Hit { path: Vec::new(), x, y, enabled: root.enabled };
    let mut c = root;
    'down: loop {
        let shown = shown(c);
        let windowed = shown.iter().rev().filter(|&&i| !c.children[i].kind.is_graphic());
        let graphic = shown.iter().rev().filter(|&&i| c.children[i].kind.is_graphic());
        for &i in windowed.chain(graphic) {
            let ch = &c.children[i];
            let is_graphic = ch.kind.is_graphic();
            let passed_over = match policy {
                HitPolicy::Input => !ch.enabled,
                HitPolicy::Cursor => false,
                HitPolicy::Drop => !ch.enabled && !is_graphic,
            };
            if passed_over || !ch.rect.contains(hit.x, hit.y) {
                continue;
            }
            hit.path.push(i);
            (hit.x, hit.y) = (hit.x - ch.rect.x, hit.y - ch.rect.y);
            hit.enabled &= ch.enabled;
            if policy == HitPolicy::Drop && is_graphic {
                break 'down;
            }
            c = ch;
            continue 'down;
        }
        break;
    }
    Some(hit)
}

/// The deepest shown, enabled control under the point (form coordinates): `hit` for input.
pub fn hit_test(root: &Control, x: i32, y: i32) -> Option<Path> {
    hit(root, x, y, HitPolicy::Input).map(|h| h.path)
}

/// The page (child index) whose tab is at the point, if the control at `path` has tabs.
pub(super) fn tab_at(
    root: &Control,
    fonts: &Fonts,
    path: &[usize],
    x: i32,
    y: i32,
) -> Option<usize> {
    let c = node(root, path)?;
    let (ox, oy) = origin(root, path);
    c.tab_rects(fonts).into_iter().find(|(_, r)| r.contains(x - ox, y - oy)).map(|(page, _)| page)
}

/// The windowed children on screen in tab order (`tab_order`, then the order of children).
pub(super) fn tab_order(c: &Control) -> Vec<usize> {
    let mut order: Vec<usize> =
        shown(c).into_iter().filter(|&i| !c.children[i].kind.is_graphic()).collect();
    order.sort_by_key(|&i| c.children[i].tab_order.unwrap_or(i32::MAX));
    order
}

/// All controls that can take the focus, in tab order: depth-first, each parent before its
/// children.
pub(super) fn focus_list(root: &Control) -> Vec<Path> {
    fn walk(c: &Control, path: &mut Path, out: &mut Vec<Path>) {
        for i in tab_order(c) {
            let ch = &c.children[i];
            if !ch.enabled {
                continue;
            }
            path.push(i);
            if takes_focus(&ch.kind) {
                out.push(path.clone());
            }
            walk(ch, path, out);
            path.pop();
        }
    }
    let mut out = Vec::new();
    walk(root, &mut Vec::new(), &mut out);
    out
}

/// The tab stops in tab order.
pub fn tab_stops(root: &Control) -> Vec<Path> {
    focus_list(root).into_iter().filter(|p| is_tab_stop(root, p)).collect()
}

/// `tab_stop`; of a group of radio buttons (same parent) only the checked one, or the first if
/// none is checked.
pub(super) fn is_tab_stop(root: &Control, path: &[usize]) -> bool {
    let Some(c) = node(root, path) else { return false };
    if is_radio(&c.kind) {
        let Some((&me, parent_path)) = path.split_last() else { return true };
        let Some(parent) = node(root, parent_path) else { return false };
        let group: Vec<usize> = tab_order(parent)
            .into_iter()
            .filter(|&i| is_radio(&parent.children[i].kind) && parent.children[i].enabled)
            .collect();
        let stop = group
            .iter()
            .copied()
            .find(|&i| is_checked(&parent.children[i]))
            .or(group.first().copied());
        return stop == Some(me);
    }
    c.tab_stop.unwrap_or_else(|| default_tab_stop(&c.kind))
}

/// Indices `0..len` in cyclic order after `from` (from the start if `None`), backwards if `back`.
pub(super) fn cycle(len: usize, from: Option<usize>, back: bool) -> impl Iterator<Item = usize> {
    let start = from.unwrap_or(if back { 0 } else { len.saturating_sub(1) });
    (1..=len).map(move |k| if back { (start + len - k) % len } else { (start + k) % len })
}

// Access keys ------------------------------------------------------------------------------------

/// What an access key does.
pub(super) enum Accel {
    /// Buttons: click without taking the focus.
    Click(Path),
    /// Check boxes: focus and toggle.
    Toggle(Path),
    /// Labels (their `focus_control`) and radio buttons: focus as by the keyboard.
    Focus(Path),
    /// Group boxes: the first tab stop inside.
    First(Path),
    /// Page controls: show the page.
    Page(Path, usize),
}

fn is_accel(caption: &str, ch: char) -> bool {
    let (text, index) = theme::parse_accel(caption);
    index.and_then(|i| text.chars().nth(i)).is_some_and(|a| a.to_lowercase().eq(ch.to_lowercase()))
}

/// The control with the access key `ch`: per parent the graphic controls first, then the
/// windowed ones, each in the order of children, a control before its children.
pub(super) fn find_accel(
    root: &Control,
    c: &Control,
    fonts: &Fonts,
    path: &mut Path,
    ch: char,
) -> Option<Accel> {
    let shown = shown(c);
    let graphic = shown.iter().filter(|&&i| c.children[i].kind.is_graphic());
    let windowed = shown.iter().filter(|&&i| !c.children[i].kind.is_graphic());
    for &i in graphic.chain(windowed) {
        let child = &c.children[i];
        if !child.enabled {
            continue;
        }
        path.push(i);
        if let Some(a) = own_accel(root, child, fonts, path, ch)
            .or_else(|| find_accel(root, child, fonts, path, ch))
        {
            return Some(a);
        }
        path.pop();
    }
    None
}

fn own_accel(
    root: &Control,
    c: &Control,
    fonts: &Fonts,
    path: &[usize],
    ch: char,
) -> Option<Accel> {
    let accel = is_accel(c.caption(), ch);
    match &c.kind {
        Kind::Label(l) if accel && l.accel => {
            let target =
                find_path(root, l.focus_control.as_deref()?).filter(|p| is_shown(root, p))?;
            Some(Accel::Focus(target))
        }
        k if is_button(k) && accel => Some(Accel::Click(path.to_vec())),
        Kind::CheckBox(_) if accel => Some(Accel::Toggle(path.to_vec())),
        Kind::RadioButton(_) if accel => Some(Accel::Focus(path.to_vec())),
        Kind::GroupBox(_) if accel => Some(Accel::First(path.to_vec())),
        Kind::Tabs(_) => {
            // the first page in page order with the key
            let page = c
                .tab_rects(fonts)
                .into_iter()
                .map(|(i, _)| i)
                .filter(|&i| is_accel(c.children[i].caption(), ch))
                .min()?;
            Some(Accel::Page(path.to_vec(), page))
        }
        _ => None,
    }
}
