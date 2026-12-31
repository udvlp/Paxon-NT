//! Dispatch points: controls with their own model get their input here. An answer that
//! is not `handled` leaves the input to the dialog behaviour (Tab, Enter, Escape,
//! arrows between buttons, access keys). Positions passed to `control_mouse` are in the
//! control's coordinates.

use crate::bitmap::Rect;
use crate::edit;
use crate::font::Fonts;
use crate::form::Control;
use crate::input::{Answer, Event, Key, Mods, MouseButton, Source};
use crate::lists::{self, Press};
use crate::widget::{Kind, ScrollBars};

use super::tree::{find_path, find_shown, has_model, is_shown, node, node_mut, origin, takes_text};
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
) -> Answer {
    let (ox, oy) = origin(root, path);
    let Some(c) = node_mut(root, path).filter(|c| has_model(&c.kind)) else {
        return Answer::default();
    };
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

/// The mouse left the window: lists and consoles drop their hot scroll bar parts.
pub(super) fn leave_all(c: &mut Control) -> bool {
    let mut changed = lists_mouse_leave(&mut c.kind);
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

/// Runs an input through the edit model of an edit or memo.
pub(super) fn edit_input(
    c: &mut Control,
    fonts: &Fonts,
    f: impl FnOnce(&mut edit::Editor) -> edit::Response,
) -> Answer {
    edit_input_with(c, fonts, |ed, _| f(ed))
}

/// `edit_input` with the areas of text and scroll bars in the control's coordinates.
pub(super) fn edit_input_with(
    c: &mut Control,
    fonts: &Fonts,
    f: impl FnOnce(&mut edit::Editor, &edit::Areas) -> edit::Response,
) -> Answer {
    let face = c.face(fonts);
    let Kind::Edit(e) = &mut c.kind else { return Answer::default() };
    let areas = edit::Areas::of(Rect::new(0, 0, c.rect.w, c.rect.h), e, &face);
    let opts = edit::Options::of(e);
    // one input lays the text out several times (the key itself, the caret scrolled into view)
    let cache = edit::LayoutCache::default();
    // the text is lent to the editor, not copied: most inputs (mouse moves) change nothing
    let mut text = std::mem::take(&mut e.text);
    let r = f(
        &mut edit::Editor {
            text: &mut text,
            state: &mut e.state,
            opts: &opts,
            measure: &face,
            area: areas.area,
            cache: Some(&cache),
        },
        &areas,
    );
    if r.handled && r.changed {
        edit::put_edited(e, text);
        return Answer::used(true, vec![Event::Change(Source::of(c))]);
    }
    e.text = text;
    Answer { handled: r.handled, repaint: r.repaint, events: Vec::new() }
}

/// Runs an input through the input line.
/// Shift+Tab counts as unused, so the dialog moves the focus back.
pub(super) fn input_line(
    c: &mut Control,
    fonts: &Fonts,
    f: impl FnOnce(
        &mut crate::inputline::InputLine,
        &crate::font::Face,
        Rect,
    ) -> crate::inputline::Response,
) -> Answer {
    let face = c.face(fonts);
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    let Some(il) = c.input_line_mut() else { return Answer::default() };
    let resp = f(il, &face, r);
    resp.answer(Source::of(c))
}

/// Bars have their input in the menus; every other kind that comes here has a model.
fn no_model(k: &Kind) -> Answer {
    debug_assert!(!takes_text(k), "{} gets no input", k.type_name());
    Answer::default()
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
) -> Answer {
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
            let used = c.console_mut().and_then(|b| b.key(&view, key, mods, clip));
            return used.map_or_else(Answer::default, |repaint| Answer::used(repaint, Vec::new()));
        }
        k => return no_model(k),
    };
    resp.answer(Source::of(c))
}

/// DISPATCH: typed text for the focused control that takes text (`takes_text`); the classes
/// of `control_key`.
pub(super) fn control_text(c: &mut Control, fonts: &Fonts, text: &str) -> Answer {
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
        Kind::Console(_) => return Answer::default(),
        k => return no_model(k),
    };
    Answer { handled: true, ..resp.answer(Source::of(c)) }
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
) -> Answer {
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
                _ => Answer::default(),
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
            let Some(b) = c.console_mut() else { return Answer::default() };
            let out = match action {
                MouseAction::Down(btn) => crate::console::Response {
                    repaint: b.mouse_down(&view, x, y, btn, clicks),
                    action: None,
                },
                MouseAction::Move => b.mouse_move(&view, x, y),
                MouseAction::Up(btn) => b.mouse_up(&view, x, y, btn),
            };
            return out.answer(Source::of(c));
        }
        (k, _) => return no_model(k),
    };
    // (a button is used whatever it did)
    let answer = resp.answer(Source::of(c));
    let handled = answer.handled || !matches!(action, MouseAction::Move);
    Answer { handled, ..answer }
}

/// DISPATCH: mouse wheel over a control with a model (a combo box reports the item the wheel
/// selects); used if something moved.
pub(super) fn control_wheel(c: &mut Control, fonts: &Fonts, lines: i32) -> Answer {
    if c.input_line().is_some() {
        let face = c.face(fonts);
        let r = Rect::new(0, 0, c.rect.w, c.rect.h);
        let moved = c.input_line_mut().is_some_and(|il| il.wheel(&face, r, lines));
        return Answer::done(moved, Vec::new());
    }
    let face = c.face(fonts);
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    let repaint = match &mut c.kind {
        Kind::Edit(e) => {
            let opts = edit::Options::of(e);
            let area = edit::Areas::of(r, e, &face).area;
            // (the wheel changes no text)
            edit::Editor {
                text: &mut e.text,
                state: &mut e.state,
                opts: &opts,
                measure: &face,
                area,
                cache: Some(&edit::LayoutCache::default()),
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
            let resp = lists::lend(cb, |cb, st| lists::combo_wheel_lines(cb, st, &face, lines));
            return resp.answer(Source::of(c));
        }
        Kind::Console(_) => {
            let view = crate::console::View::new(r, &face);
            c.console_mut().is_some_and(|b| b.wheel_delta(&view, lines * 120 / lists::WHEEL_LINES))
        }
        k => return no_model(k),
    };
    Answer::done(repaint, Vec::new())
}

/// The mouse left a list box, list view or combo box: the hot parts of its bars go dark.
fn lists_mouse_leave(kind: &mut Kind) -> bool {
    match kind {
        Kind::ListBox(lb) => lb.list.vbar.mouse_leave(),
        Kind::ListView(lv) => lv.list.vbar.mouse_leave() | lv.list.hbar.mouse_leave(),
        Kind::ComboBox(cb) => cb.list.vbar.mouse_leave(),
        _ => false,
    }
}
