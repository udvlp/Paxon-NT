//! Dispatch points: controls with their own model get their input here. Each function returns
//! `None` when the input is not handled; then the dialog behaviour applies (Tab, Enter, Escape,
//! arrows between buttons, access keys). Positions passed to `control_mouse` are in the
//! control's coordinates.

use crate::bitmap::Rect;
use crate::edit;
use crate::font::Fonts;
use crate::form::Control;
use crate::input::{Event, Key, Mods, MouseButton, Source};
use crate::lists::{self, Press};
use crate::widget::{Kind, ScrollBars};

use super::tree::{find_path, find_shown, has_model, is_shown, node, node_mut, origin};
use super::{MouseAction, Path};

#[allow(clippy::too_many_arguments)]
pub(super) fn forward_mouse(
    root: &mut Control,
    fonts: &Fonts,
    path: &[usize],
    action: MouseAction,
    x: i32,
    y: i32,
    mods: Mods,
    clicks: u32,
) -> Option<Vec<Event>> {
    let (ox, oy) = origin(root, path);
    let c = node_mut(root, path).filter(|c| has_model(&c.kind))?;
    control_mouse(c, fonts, action, x - ox, y - oy, mods, clicks)
}

/// An edit that gets the focus other than by the mouse selects all (`auto_select`).
pub(super) fn auto_select(root: &mut Control, path: &[usize]) {
    let Some(c) = node_mut(root, path) else { return };
    match &mut c.kind {
        Kind::Edit(e) => {
            let opts = edit::Options::of(e);
            e.state.focus_by_keyboard(&e.text, &opts);
        }
        // Windows selects a combo box's edit text when it gets the focus.
        Kind::ComboBox(cb) if lists::is_editable(cb) => cb.edit.select_all(&cb.text),
        _ => {}
    }
}

/// A click on an arrow of the up-down control at `path` (`UDS_SETBUDDYINT`): the number in its
/// buddy (else `position`) plus or minus `increment`, kept within `min` and `max`, goes
/// into the buddy, which reports the change.
pub(super) fn updown_step(root: &mut Control, path: &[usize], up: bool) -> Vec<Event> {
    let Some(Kind::UpDown(ud)) = node(root, path).map(|c| &c.kind) else { return Vec::new() };
    let (min, max, inc, pos) = (ud.min, ud.max, ud.increment, ud.position);
    let (lo, hi) = (min.min(max), min.max(max));
    let Some(buddy) = ud.buddy.clone() else { return Vec::new() };
    let Some(b) = find_path(root, &buddy).filter(|p| is_shown(root, p)) else { return Vec::new() };
    let b = node_mut(root, &b).expect("buddy path");
    let Kind::Edit(e) = &mut b.kind else { return Vec::new() };
    let cur = e.text.trim().parse::<i64>().unwrap_or(pos);
    // the number in the buddy is the user's: any i64
    let new = if up == (min <= max) { cur.saturating_add(inc) } else { cur.saturating_sub(inc) };
    let new = new.clamp(lo, hi);
    let new_text = new.to_string();
    if new_text == e.text {
        return Vec::new();
    }
    edit::set_text(e, &new_text);
    e.state.select_all(&new_text);
    let name = Source::of(b);
    if let Some(Kind::UpDown(ud)) = node_mut(root, path).map(|c| &mut c.kind) {
        ud.position = new;
    }
    vec![Event::Change(name)]
}

/// Controls where a held left button repeats (scroll bar arrows, selecting beyond the edge).
pub(super) fn repeats(k: &Kind) -> bool {
    matches!(k, Kind::ListBox(_) | Kind::ListView(_) | Kind::Console(_) | Kind::InputLine(_))
        || matches!(k, Kind::Edit(e) if e.multiline && e.scroll_bars != ScrollBars::None)
}

/// The combo box whose list is dropped down.
pub(super) fn dropped_combo(root: &Control) -> Option<Path> {
    find_shown(root, &|c| matches!(&c.kind, Kind::ComboBox(cb) if cb.dropped))
}

/// Where the drop-down list of the combo box at `path` lies in the form.
pub(super) fn dropdown_at(root: &Control, fonts: &Fonts, path: &[usize]) -> Rect {
    let (ox, oy) = origin(root, path);
    let c = node(root, path).expect("combo box path");
    c.dropdown_rect(
        &c.face(fonts),
        Rect::new(ox, oy, c.rect.w, c.rect.h),
        Rect::new(0, 0, root.rect.w, root.rect.h),
    )
}

/// The events of a list's response: `Event::Change` when the selection changed.
pub(super) fn list_events(c: &Control, r: lists::Response) -> Vec<Event> {
    let mut events = Vec::new();
    if r.changed {
        events.push(Event::Change(Source::of(c)));
    }
    if r.double_click {
        events.push(Event::DoubleClick(Source::of(c)));
    }
    if let Some(col) = r.column {
        events.push(Event::ColumnClick(Source::of(c), col));
    }
    events
}

/// The mouse left the window: lists and consoles drop their hot scroll bar parts.
pub(super) fn leave_all(c: &mut Control) -> bool {
    let mut changed = lists::mouse_leave(&mut c.kind).repaint;
    if let Some(b) = c.console_mut() {
        changed |= b.mouse_leave();
    }
    if let Some(i) = c.input_line_mut() {
        changed |= i.mouse_leave();
    }
    if let Kind::Edit(e) = &mut c.kind {
        changed |= e.state.bars_mouse_leave();
    }
    for child in &mut c.children {
        changed |= leave_all(child);
    }
    changed
}

/// Runs an input through the edit model of an edit or memo; `None` if it did not use it.
pub(super) fn edit_input(
    c: &mut Control,
    fonts: &Fonts,
    f: impl FnOnce(&mut edit::Editor) -> edit::Response,
) -> Option<Vec<Event>> {
    edit_input_with(c, fonts, |ed, _| f(ed))
}

/// `edit_input` with the areas of text and scroll bars in the control's coordinates.
pub(super) fn edit_input_with(
    c: &mut Control,
    fonts: &Fonts,
    f: impl FnOnce(&mut edit::Editor, &edit::Areas) -> edit::Response,
) -> Option<Vec<Event>> {
    let face = c.face(fonts);
    let Kind::Edit(e) = &mut c.kind else { return None };
    let areas = edit::Areas::of(Rect::new(0, 0, c.rect.w, c.rect.h), e, &face);
    let opts = edit::Options::of(e);
    // the text is lent to the editor, not copied: most inputs (mouse moves) change nothing
    let mut text = std::mem::take(&mut e.text);
    let r = f(
        &mut edit::Editor {
            text: &mut text,
            state: &mut e.state,
            opts: &opts,
            measure: &face,
            area: areas.area,
            cache: None,
        },
        &areas,
    );
    if r.handled && r.changed {
        edit::set_text(e, &text);
        return Some(vec![Event::Change(Source::of(c))]);
    }
    e.text = text;
    r.handled.then(Vec::new)
}

/// Runs an input through the input line; `None` if it did not use it.
/// Shift+Tab counts as unused, so the dialog moves the focus back.
pub(super) fn input_line(
    c: &mut Control,
    fonts: &Fonts,
    f: impl FnOnce(
        &mut crate::inputline::InputLine,
        &crate::font::Face,
        Rect,
    ) -> crate::inputline::Response,
) -> Option<Vec<Event>> {
    let face = c.face(fonts);
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    let il = c.input_line_mut()?;
    let resp = f(il, &face, r);
    if resp.focus_previous || (!resp.handled && !resp.repaint) {
        return None;
    }
    let mut events = Vec::new();
    if resp.changed {
        events.push(Event::Change(Source::of(c)));
    }
    if let Some(text) = resp.send {
        events.push(Event::SendText(Source::of(c), text));
    }
    if resp.context_menu {
        events.push(Event::ContextPopup(Source::of(c)));
    }
    Some(events)
}

/// DISPATCH: keys for the focused control with a model (`has_model`): edits and memos
/// (edit/), the input line (inputline.rs), combo boxes and lists (lists/), consoles
/// (console/).
pub(super) fn control_key(
    c: &mut Control,
    fonts: &Fonts,
    key: Key,
    mods: Mods,
    clip: &mut dyn edit::Clipboard,
) -> Option<Vec<Event>> {
    let face = c.face(fonts);
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    if c.input_line().is_some() {
        return input_line(c, fonts, |il, m, r| il.key(m, r, key, mods, clip));
    }
    let resp = match &mut c.kind {
        Kind::Edit(_) => return edit_input(c, fonts, |ed| ed.key(key, mods, clip)),
        Kind::ListBox(lb) => {
            lists::lend(lb, |lb, st| lists::listbox_key(lb, st, r, &face, key, mods))
        }
        Kind::ListView(lv) => lists::lend(lv, |lv, st| {
            lists::ListViewAt { lv, r, face: &face, assets: &fonts.assets() }
                .key_down(st, key, mods)
        }),
        Kind::ComboBox(cb) => {
            lists::lend(cb, |cb, st| lists::combo_text_key(cb, st, r, &face, key, mods, clip))
        }
        Kind::Console(_) => {
            let view = crate::console::View::new(r, &face);
            return c.console_mut()?.key(&view, key, mods, clip).map(|_| Vec::new());
        }
        _ => return None,
    };
    (resp.repaint || resp.changed).then(|| list_events(c, resp))
}

/// DISPATCH: typed text for the focused control that takes text (`takes_text`); the classes
/// of `control_key`.
pub(super) fn control_text(c: &mut Control, fonts: &Fonts, text: &str) -> Option<Vec<Event>> {
    let face = c.face(fonts);
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    if c.input_line().is_some() {
        return input_line(c, fonts, |il, m, r| il.input(m, r, text));
    }
    let resp = match &mut c.kind {
        Kind::Edit(_) => return edit_input(c, fonts, |ed| ed.input(text)),
        Kind::ListBox(lb) => lists::lend(lb, |lb, st| lists::listbox_text(lb, st, r, &face, text)),
        Kind::ListView(lv) => lists::lend(lv, |lv, st| {
            lists::ListViewAt { lv, r, face: &face, assets: &fonts.assets() }.text(st, text)
        }),
        Kind::ComboBox(cb) => {
            lists::lend(cb, |cb, st| lists::combo_text_input(cb, st, r, &face, text))
        }
        _ => return None,
    };
    Some(list_events(c, resp))
}

/// DISPATCH: mouse on a control with a model: buttons down and up on the control under the
/// mouse (up on the one with the capture), moves over it or while it has the capture; the
/// classes of `control_key`. `(x, y)` in the control's coordinates; `clicks` counts a double
/// click as 2. A left button down has already focused the control and captured the mouse.
fn control_mouse(
    c: &mut Control,
    fonts: &Fonts,
    action: MouseAction,
    x: i32,
    y: i32,
    mods: Mods,
    clicks: u32,
) -> Option<Vec<Event>> {
    let face = c.face(fonts);
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    if c.input_line().is_some() {
        return input_line(c, fonts, |il, m, r| match action {
            MouseAction::Down(b) => il.mouse_down(m, r, x, y, b, mods.shift, clicks),
            MouseAction::Move => il.mouse_move(m, r, x, y),
            MouseAction::Up(b) => il.mouse_up(m, r, x, y, b),
        });
    }
    let resp = match (&mut c.kind, action) {
        (Kind::Edit(_), _) => {
            // a memo's scroll bars come first, the text gets the rest
            let handled = |repaint| edit::Response { handled: true, repaint, ..Default::default() };
            return match action {
                MouseAction::Down(MouseButton::Left) => {
                    edit_input_with(c, fonts, |ed, a| match ed.bars_mouse_down(a, x, y) {
                        Some(repaint) => handled(repaint),
                        None => ed.mouse_down(x, y, mods.shift, clicks),
                    })
                }
                MouseAction::Move => edit_input_with(c, fonts, |ed, a| {
                    let (repaint, captured) = ed.bars_mouse_move(a, x, y);
                    if captured {
                        return handled(repaint);
                    }
                    let mut r = ed.mouse_move(x, y);
                    r.repaint |= repaint;
                    r.handled |= repaint;
                    r
                }),
                MouseAction::Up(MouseButton::Left) => edit_input(c, fonts, |ed| {
                    let repaint = ed.bars_mouse_up();
                    let mut r = ed.mouse_up();
                    r.repaint |= repaint;
                    r.handled |= repaint;
                    r
                }),
                _ => None,
            };
        }
        (Kind::ListBox(lb), MouseAction::Down(b)) => lists::lend(lb, |lb, st| {
            lists::listbox_press(
                lb,
                &mut c.ui,
                st,
                r,
                &face,
                Press { x, y, button: b, mods, clicks },
            )
        }),
        (Kind::ListBox(lb), MouseAction::Move) => {
            lists::lend(lb, |lb, st| lists::listbox_mouse_move(lb, &mut c.ui, st, r, &face, x, y))
        }
        (Kind::ListBox(lb), MouseAction::Up(b)) => {
            lists::listbox_mouse_up(&mut c.ui, &mut lb.list, b)
        }
        (Kind::ListView(lv), MouseAction::Down(b)) => lists::lend(lv, |lv, st| {
            let assets = fonts.assets();
            lists::ListViewAt { lv, r, face: &face, assets: &assets }
                .press(st, Press { x, y, button: b, mods, clicks })
        }),
        (Kind::ListView(lv), MouseAction::Move) => lists::lend(lv, |lv, st| {
            lists::ListViewAt { lv, r, face: &face, assets: &fonts.assets() }.mouse_move(st, x, y)
        }),
        (Kind::ListView(lv), MouseAction::Up(b)) => lists::listview_mouse_up(&mut lv.list, b),
        (Kind::ComboBox(cb), MouseAction::Down(b)) => lists::lend(cb, |cb, st| {
            lists::combo_press(cb, st, r, &face, Press { x, y, button: b, mods, clicks })
        }),
        (Kind::ComboBox(cb), MouseAction::Move) => lists::combo_drag(cb, r, &face, x, y),
        (Kind::ComboBox(cb), MouseAction::Up(b)) => lists::combo_release(cb, r, &face, b),
        (Kind::Console(_), _) => {
            let view = crate::console::View::new(r, &face);
            let b = c.console_mut()?;
            let out = match action {
                MouseAction::Down(btn) => crate::console::Response {
                    repaint: b.mouse_down(&view, x, y, btn, clicks),
                    action: None,
                },
                MouseAction::Move => b.mouse_move(&view, x, y),
                MouseAction::Up(btn) => b.mouse_up(&view, x, y, btn),
            };
            let source = Source::of(c);
            return match out.action {
                Some(crate::console::Action::GutterClick(line)) => {
                    Some(vec![Event::GutterClick(source, line)])
                }
                Some(crate::console::Action::OpenLink(url)) => {
                    Some(vec![Event::OpenLink(source, url)])
                }
                Some(crate::console::Action::DragText(text)) => {
                    Some(vec![Event::DragText(source, text)])
                }
                None => out.repaint.then(Vec::new),
            };
        }
        _ => return None,
    };
    Some(list_events(c, resp))
        .filter(|e| !e.is_empty() || resp.repaint || !matches!(action, MouseAction::Move))
}

/// DISPATCH: mouse wheel over a control with a model; returns whether to repaint.
pub(super) fn control_wheel(c: &mut Control, fonts: &Fonts, lines: i32) -> bool {
    if c.input_line().is_some() {
        let face = c.face(fonts);
        let r = Rect::new(0, 0, c.rect.w, c.rect.h);
        return c.input_line_mut().is_some_and(|il| il.wheel(&face, r, lines));
    }
    let face = c.face(fonts);
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    match &mut c.kind {
        Kind::Edit(e) => {
            let opts = edit::Options::of(e);
            let mut text = e.text.clone();
            let area = edit::Areas::of(r, e, &face).area;
            edit::Editor {
                text: &mut text,
                state: &mut e.state,
                opts: &opts,
                measure: &face,
                area,
                cache: None,
            }
            .wheel(lines)
        }
        Kind::ListBox(lb) => {
            lists::lend(lb, |lb, st| lists::listbox_wheel(lb, st, r, &face, lines)).repaint
        }
        Kind::ListView(lv) => {
            lists::lend(lv, |lv, st| {
                lists::ListViewAt { lv, r, face: &face, assets: &fonts.assets() }.wheel(st, lines)
            })
            .repaint
        }
        Kind::ComboBox(cb) => {
            lists::lend(cb, |cb, st| lists::combo_wheel_lines(cb, st, &face, lines)).repaint
        }
        Kind::Console(_) => {
            let view = crate::console::View::new(r, &face);
            c.console_mut().is_some_and(|b| b.wheel_delta(&view, lines * 120 / lists::WHEEL_LINES))
        }
        _ => false,
    }
}
