//! Which hint applies where: the control, toolbar item or status bar panel under the mouse,
//! and the control a drop goes to.

use crate::bitmap::Rect;
use crate::form::Control;
use crate::menu::Menus;
use crate::widget::Kind;

use super::{Target, short_hint};

/// The hint target at (`x`, `y`) in form coordinates; `None` where no control shows hints.
/// `menus`: the form's bars.
pub fn target_at(root: &Control, menus: &Menus, x: i32, y: i32) -> Option<Target> {
    let (path, ox, oy) = drag_target(root, x, y)?;
    // the controls from the form to the one under the mouse, their origins, `show_hint`
    let mut chain: Vec<(&Control, i32, i32, bool)> = Vec::new();
    let mut c = root;
    let mut show = root.show_hint.unwrap_or(false);
    let (mut cx, mut cy) = (ox, oy);
    chain.push((c, cx, cy, show));
    for &i in &path {
        c = &c.children[i];
        (cx, cy) = (cx + c.rect.x, cy + c.rect.y);
        show = c.show_hint.unwrap_or(show);
        chain.push((c, cx, cy, show));
    }
    let key = |n: usize| format!("{:?}", &path[..n]);
    let (last, _, _, last_show) = *chain.last()?;
    // a toolbar of a dock under the mouse: it is a control of its own
    if let Some(bar) = menus.bars.iter().find(|b| {
        last.bars().iter().any(|t| std::ptr::eq(t, b.toolbar())) && b.rect().contains(x, y)
    }) && bar.toolbar().show_hint.unwrap_or(last_show)
    {
        let key = format!("{}/{}", key(path.len()), bar.name());
        let element = bar.item_at(x, y);
        let hint = element.and_then(|i| {
            let item = bar.item_obj(i)?;
            let rect = bar.item_rects()[i];
            Some(item.hint.as_str())
                .filter(|h| !h.is_empty())
                .map(|h| (short_hint(h).to_string(), rect))
        });
        return Some(match hint {
            Some((text, rect)) => Target::new(key, text, rect),
            None => Target::new(key, String::new(), bar.rect()),
        });
    }
    let n = chain.iter().rposition(|&(_, _, _, s)| s)?;
    let (hc, hx, hy, _) = chain[n];
    let text = chain[..=n]
        .iter()
        .rev()
        .find_map(|(c, ..)| Some(c.hint.as_str()).filter(|h| !h.is_empty()))
        .unwrap_or("");
    let mut target =
        Target::new(key(n), short_hint(text).to_string(), Rect::new(hx, hy, hc.rect.w, hc.rect.h));
    if let Some((hint, r)) = status_panel_at(hc, x - hx, y - hy) {
        // a status bar panel: its whole hint
        target.text = hint;
        target.rect = r.offset(hx, hy);
    }
    if let Kind::TitleBar(bar) = &hc.kind {
        // a title bar's symbol: its whole hint; elsewhere on the bar none
        let icon = bar.icon_at(hc.rect.w, x - hx, y - hy);
        target.text = icon.map(|(i, _)| i.hint.clone()).unwrap_or_default();
        if let Some((_, r)) = icon {
            target.rect = r.offset(hx, hy);
        }
    }
    Some(target)
}

/// The name of what is under (`x`, `y`) for something dropped there: an element of a toolbar
/// in a dock, else the control.
pub fn drop_target_at(root: &Control, menus: &Menus, x: i32, y: i32) -> Option<String> {
    let (path, _, _) = drag_target(root, x, y)?;
    let mut c = root;
    for &i in &path {
        c = &c.children[i];
    }
    if let Some(bar) = menus
        .bars
        .iter()
        .find(|b| c.bars().iter().any(|t| std::ptr::eq(t, b.toolbar())) && b.rect().contains(x, y))
    {
        let element = bar.item_at(x, y).and_then(|i| bar.item_obj(i));
        return Some(element.map_or_else(|| bar.name().to_string(), |o| o.name.clone()));
    }
    Some(c.name.clone())
}

/// The path of the control `drop_target_at` names for the point.
pub fn drop_path_at(root: &Control, x: i32, y: i32) -> Option<Vec<usize>> {
    drag_target(root, x, y).map(|(path, _, _)| path)
}

/// The control under the point for hints and dropping (`HitPolicy::Drop`): its path and the
/// form's origin.
fn drag_target(root: &Control, x: i32, y: i32) -> Option<(Vec<usize>, i32, i32)> {
    let (ox, oy) = crate::interact::origin(root, &[]);
    crate::interact::hit(root, x, y, crate::interact::HitPolicy::Drop).map(|h| (h.path, ox, oy))
}

/// The status bar panel at (`x`, `y`) in the bar's coordinates: its hint and bounds (from 2 px
/// below the top, as `toolbar::paint_statusbar` lays them out).
fn status_panel_at(bar: &Control, x: i32, y: i32) -> Option<(String, Rect)> {
    let Kind::StatusBar(panes) = &bar.kind else { return None };
    panes.iter().zip(crate::widget::pane_bounds(panes, bar.rect.w)).find_map(|(pane, at)| {
        let (left, size) = at?;
        let r = Rect::new(left, 2, size, bar.rect.h - 2);
        r.contains(x, y).then(|| (pane.hint.clone(), r))
    })
}
