//! Layout of controls: tabs, docked bars, alignment and anchors, sizes.

use super::{Align, Control};
use crate::bitmap::Rect;
use crate::font::{Face, Fonts, ScaledFonts};
use crate::images::Assets;
use crate::theme;
use crate::widget::{self, Kind};

/// The shown bars of a dock with their items.
type DockBars<'a> = Vec<(&'a widget::Toolbar, Vec<crate::toolbar::Item>)>;

impl Control {
    /// The area for aligned children, in the control's own coordinates.
    pub fn client_rect(&self, fonts: &Fonts) -> Rect {
        let (w, h) = (self.rect.w, self.rect.h);
        match &self.kind {
            Kind::Tabs(t) if t.hidden => {
                // tabs drawn as hidden buttons (measured)
                let top = if t.bottom { 4 } else { 6 };
                Rect::new(4, top, w - 8, h - 10)
            }
            Kind::Tabs(_) => {
                let th = self.tab_height(fonts);
                theme::tab_page_rect(Rect::new(0, 0, w, h), th)
            }
            Kind::Panel(p) => {
                let bw = p.edge_width;
                let mut inset = p.border_width;
                if p.single_border {
                    inset += 2;
                }
                if p.outer_edge != widget::Edge::None {
                    inset += bw;
                }
                if p.inner_edge != widget::Edge::None {
                    inset += bw;
                }
                Rect::new(inset, inset, w - 2 * inset, h - 2 * inset)
            }
            Kind::GroupBox(_) => {
                let th = self.face(fonts).height();
                Rect::new(2, th + 2, w - 4, h - th - 4)
            }
            _ => Rect::new(0, 0, w, h),
        }
    }

    pub(super) fn tab_height(&self, fonts: &Fonts) -> i32 {
        match &self.kind {
            Kind::Tabs(t) if t.tab_height > 0 => t.tab_height,
            _ => self.face(fonts).height() + 5,
        }
    }

    fn tab_visible(&self) -> bool {
        !matches!(&self.kind, Kind::TabPage(p) if !p.tab_visible)
    }

    /// Tabs: the name of the active page.
    pub fn active_page_name(&self) -> &str {
        match &self.kind {
            Kind::Tabs(t) => &t.active_page,
            _ => "",
        }
    }

    /// Tabs: shows the page `name`.
    pub fn set_active_page(&mut self, name: &str) {
        if let Kind::Tabs(t) = &mut self.kind {
            t.active_page = name.to_string();
        }
    }

    /// Tabs: the child shown, the active page or else the first page with a tab.
    pub fn active_page(&self) -> Option<usize> {
        let active = self.active_page_name();
        let named = self.children.iter().position(|p| p.name == active);
        named.or_else(|| self.children.iter().position(Control::tab_visible))
    }

    /// Tabs: the indices of the children with a tab, and the position of the active one among
    /// them.
    pub(crate) fn tab_pages(&self) -> (Vec<usize>, usize) {
        let pages: Vec<usize> =
            (0..self.children.len()).filter(|&i| self.children[i].tab_visible()).collect();
        let active_name = self.active_page_name();
        let active = pages.iter().position(|&i| self.children[i].name == active_name).unwrap_or(0);
        (pages, active)
    }

    /// Stacks: the page shown.
    pub fn page_index(&self) -> usize {
        match &self.kind {
            Kind::Stack(s) => s.page_index,
            _ => 0,
        }
    }

    /// Tabs with visible tabs: each tab's page (child index) and rectangle in the control's
    /// coordinates, the active tab first. Their widths depend on the scale drawn at, as those
    /// of their captions do.
    pub fn tab_rects<'a>(&self, fonts: impl Into<ScaledFonts<'a>>) -> Vec<(usize, Rect)> {
        if !matches!(&self.kind, Kind::Tabs(t) if !t.hidden) {
            return Vec::new();
        }
        let fonts = fonts.into();
        let (pages, active) = self.tab_pages();
        let captions: Vec<String> =
            pages.iter().map(|&i| self.children[i].caption().to_string()).collect();
        let r = Rect::new(0, 0, self.rect.w, self.rect.h);
        let (height, face) = (self.tab_height(fonts.logical()), self.scaled_face(fonts));
        let rects = theme::tab_rects(r, &captions, active, height, &face, fonts.scale());
        let mut tabs: Vec<(usize, Rect)> = pages.into_iter().zip(rects).collect();
        if active < tabs.len() {
            let a = tabs.remove(active);
            tabs.insert(0, a);
        }
        tabs
    }

    /// The text of an input line or memo whose size has changed: no empty lines below it while
    /// there are some above, and a caret that was in view stays there.
    fn keep_text_in_view(&mut self, fonts: &Fonts) {
        let size = (self.rect.w, self.rect.h);
        let state = match &mut self.kind {
            Kind::InputLine(il) => &mut il.state,
            Kind::Edit(e) if e.multiline => &mut e.state,
            _ => return,
        };
        let Some(before) = state.fitted.replace(size).filter(|&b| b != size) else { return };
        let face = self.face(fonts);
        let [was, r] = [before, size].map(|(w, h)| Rect::new(0, 0, w, h));
        let seen = |caret: Rect| caret.y >= 0 && caret.bottom() <= was.h;
        match &mut self.kind {
            Kind::InputLine(il) if seen(il.caret_rect(&face, was)) => il.scroll_to_caret(&face, r),
            Kind::InputLine(il) => {
                il.wheel(&face, r, 0);
            }
            Kind::Edit(e) => {
                let opts = crate::edit::Options::of(e);
                let [was, area] = [was, r].map(|r| crate::edit::Areas::of(r, e, &face).area);
                let seen = seen(crate::edit::caret_rect(&e.text, &e.state, &opts, &face, was));
                let mut ed = crate::edit::Editor {
                    text: &mut e.text,
                    state: &mut e.state,
                    opts: &opts,
                    measure: &face,
                    area,
                    cache: None,
                };
                if seen {
                    ed.scroll_to_caret();
                } else {
                    ed.wheel(0);
                }
            }
            _ => {}
        }
    }

    /// Lays out the subtree: pages fill their parent, aligned controls their parent.
    pub fn layout(&mut self, fonts: &Fonts) {
        self.keep_text_in_view(fonts);
        let client = self.client_rect(fonts);
        // a page takes its new place; once it has had one, its controls follow their anchors
        // (also down to nothing and back in a window made too small for them)
        let place = |c: &mut Control, r: Rect| {
            if c.rect == Rect::default() {
                c.rect = r;
            } else {
                (c.rect.x, c.rect.y) = (r.x, r.y);
                c.set_size(r.w, r.h, fonts);
            }
        };
        match self.kind {
            Kind::Tabs(_) => {
                for c in &mut self.children {
                    place(c, client);
                }
            }
            Kind::Stack(_) => {
                let r = Rect::new(0, 0, self.rect.w, self.rect.h);
                for c in &mut self.children {
                    place(c, r);
                }
            }
            _ => {
                self.align_children(client);
                self.place_pane_controls();
                // docks are as high as their rows at the width they got, panels with
                // `fit_dock` as their dock (at least 4 px), growing upwards; a change aligns
                // the controls again
                let face = crate::toolbar::menu_face(fonts);
                let assets = fonts.assets();
                for _ in 0..3 {
                    let mut changed = false;
                    for c in &mut self.children {
                        let h = match c.dock_height(&face, &assets) {
                            Some(h) => Some(h),
                            None => c.fitted_height(fonts),
                        };
                        if let Some(h) = h.filter(|&h| h != c.rect.h) {
                            if c.align == Align::Bottom {
                                c.rect.y = c.rect.bottom() - h;
                            }
                            c.rect.h = h;
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                    self.align_children(client);
                }
            }
        }
        for c in &mut self.children {
            c.layout(fonts);
        }
    }

    /// A status bar: the controls of its panes over the pane's content (TPaxonStatusbar
    /// `ContentRect`; hidden with a pane beyond the right edge).
    fn place_pane_controls(&mut self) {
        let Kind::StatusBar(panes) = &self.kind else { return };
        let bounds = widget::pane_bounds(panes, self.rect.w);
        let h = self.rect.h;
        for (pane, at) in panes.iter().zip(bounds) {
            let Some(name) = &pane.control else { continue };
            let Some(c) = self.children.iter_mut().find(|c| &c.name == name) else { continue };
            c.rect = match at {
                Some((left, size)) if pane.framed => Rect::new(left + 1, 3, size - 4, h - 4),
                Some((left, size)) => Rect::new(left, 2, size, h - 2),
                None => Rect::new(0, 0, 0, 0),
            };
        }
    }

    /// For a panel with `fit_dock`: the height of the first dock inside it once laid out at
    /// the panel's width, at least 4.
    fn fitted_height(&mut self, fonts: &Fonts) -> Option<i32> {
        fn dock(c: &Control) -> Option<&Control> {
            if matches!(c.kind, Kind::Dock(_)) {
                return Some(c);
            }
            c.children.iter().filter(|c| c.visible).find_map(dock)
        }
        if !matches!(&self.kind, Kind::Panel(p) if p.fit_dock) {
            return None;
        }
        self.layout(fonts);
        dock(self).map(|d| d.rect.h.max(4))
    }

    /// `Align` in this order: top, bottom, left, right, fill.
    fn align_children(&mut self, mut area: Rect) {
        for align in [Align::Top, Align::Bottom, Align::Left, Align::Right, Align::Fill] {
            let mut idx: Vec<usize> = (0..self.children.len())
                .filter(|&i| self.children[i].align == align && self.children[i].visible)
                .collect();
            idx.sort_by_key(|&i| {
                let r = self.children[i].rect;
                match align {
                    Align::Top => r.y,
                    Align::Bottom => -r.bottom(),
                    Align::Left => r.x,
                    Align::Right => -r.right(),
                    _ => 0,
                }
            });
            for i in idx {
                let r = &mut self.children[i].rect;
                match align {
                    Align::Top => {
                        *r = Rect::new(area.x, area.y, area.w, r.h);
                        area.y += r.h;
                        area.h -= r.h;
                    }
                    Align::Bottom => {
                        *r = Rect::new(area.x, area.bottom() - r.h, area.w, r.h);
                        area.h -= r.h;
                    }
                    Align::Left => {
                        *r = Rect::new(area.x, area.y, r.w, area.h);
                        area.x += r.w;
                        area.w -= r.w;
                    }
                    Align::Right => {
                        *r = Rect::new(area.right() - r.w, area.y, r.w, area.h);
                        area.w -= r.w;
                    }
                    Align::Fill => *r = area,
                    Align::None => {}
                }
            }
        }
    }

    /// Changes the size; children follow their anchors, then layout runs again.
    pub fn set_size(&mut self, w: i32, h: i32, fonts: &Fonts) {
        let (dx, dy) = (w - self.rect.w, h - self.rect.h);
        if dx == 0 && dy == 0 {
            return;
        }
        self.rect.w = w;
        self.rect.h = h;
        for c in &mut self.children {
            if c.align != Align::None {
                continue;
            }
            let mut r = c.rect;
            // half of the change, the odd pixel kept for the next one
            let half = |d: i32, rest: &mut i32| {
                let total = d + *rest;
                *rest = total.rem_euclid(2);
                total.div_euclid(2)
            };
            match (c.anchors.left, c.anchors.right) {
                (true, true) => r.w += dx,
                (false, true) => r.x += dx,
                (false, false) => r.x += half(dx, &mut c.centre_rest.0),
                (true, false) => {}
            }
            let part = c.share.as_mut().map(|s| s.grow(dy));
            match (c.anchors.top, c.anchors.bottom) {
                (_, grows) if let Some((down, more)) = part => {
                    r.y += down;
                    r.h += if grows { more } else { 0 };
                }
                (true, true) => r.h += dy,
                (false, true) => r.y += dy,
                (false, false) => r.y += half(dy, &mut c.centre_rest.1),
                (true, false) => {}
            }
            c.rect.x = r.x;
            c.rect.y = r.y;
            c.set_size(r.w, r.h, fonts);
        }
        self.layout(fonts);
    }

    /// Gives a window the outer size `w` × `h` (frame included, as stored from the last time):
    /// the client area is that less the frame of Windows 11 at 96 dpi.
    pub fn set_outer_size(&mut self, w: i32, h: i32, fonts: &Fonts) {
        let Some(win) = self.window_mut() else { return };
        win.outer_size = Some((w, h));
        let (fw, fh) = match win.border {
            widget::Border::None => (0, 0),
            _ => (16, 39),
        };
        let bw = 2 * win.border_width.max(0);
        self.set_size(w - fw - bw, h - fh - bw, fonts);
    }

    /// Moves the controls of `sub` (a form) onto the control `target`, as the settings dialog
    /// does with its pages: the form takes the size of the target first.
    pub fn embed(&mut self, target: &str, mut sub: Control, fonts: &Fonts) -> bool {
        let Some(t) = self.find_mut(target) else { return false };
        sub.set_size(t.rect.w, t.rect.h, fonts);
        t.children.extend(sub.children);
        t.menus.extend(sub.menus);
        t.layout(fonts);
        true
    }

    /// Bar of a dock in dock coordinates, with its items and the index of its open submenu.
    pub(super) fn dock_bars(
        &self,
        face: &crate::font::Face,
        assets: &Assets,
    ) -> Vec<(Rect, &widget::Toolbar, Vec<crate::toolbar::Item>, Option<usize>)> {
        let (bars, rects, _) = self.dock_layout(face, assets);
        bars.into_iter()
            .zip(rects)
            .map(|((bar, items), r)| {
                let open = bar
                    .open_menu
                    .as_deref()
                    .and_then(|n| bar.items.iter().filter(|c| c.visible).position(|c| c.name == n));
                (r, bar, items, open)
            })
            .collect()
    }

    /// The height of a dock at its width: the sum of its rows (wrapping bars make them
    /// higher); `None` for other controls.
    fn dock_height(&self, face: &crate::font::Face, assets: &Assets) -> Option<i32> {
        if !matches!(self.kind, Kind::Dock(_)) {
            return None;
        }
        Some(self.dock_layout(face, assets).2)
    }

    /// The shown bars of a dock with their items, their rects in dock coordinates and the
    /// dock's height.
    fn dock_layout(
        &self,
        face: &crate::font::Face,
        assets: &Assets,
    ) -> (DockBars<'_>, Vec<Rect>, i32) {
        let bars: DockBars<'_> = self
            .bars()
            .iter()
            .filter(|b| b.visible)
            .map(|bar| {
                (bar, crate::toolbar::items(&bar.items, &crate::toolbar::View::of(bar, assets)))
            })
            .collect();
        let refs: Vec<(&widget::Toolbar, &[crate::toolbar::Item])> =
            bars.iter().map(|(b, i)| (*b, i.as_slice())).collect();
        let (rects, height) = crate::toolbar::dock_layout(self.rect.w, &refs, face);
        (bars, rects, height)
    }

    /// The drop-down list of a combo box at `combo` (its rect in form coordinates).
    pub fn dropdown_rect(&self, face: &Face, combo: Rect, bounds: Rect) -> Rect {
        let Kind::ComboBox(cb) = &self.kind else { return combo };
        crate::lists::dropdown_rect(
            combo,
            cb.items.len(),
            crate::lists::drop_count(cb),
            face,
            bounds,
        )
    }
}
