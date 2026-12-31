//! Interactive menus and toolbars: what the bars, their modal menu loop and the form's key
//! handling do with the mouse and the keyboard.
//!
//! `Menus` is a snapshot of a form's bars (geometry and items, taken from the objects that the
//! docks keep); `MenuState` is what is hot, pressed and open. While a menu is open or the
//! menu bar is in menu mode (`MenuState::is_active`), all mouse and keyboard input belongs to
//! the menus (a modal menu loop). Positions are logical pixels in the form's client
//! area.

use portable::time::{Duration, Instant};
use std::rc::Rc;

use crate::bitmap::{Bitmap, Rect};
use crate::font::{Face, ScaledFonts};
use crate::form::Control;
use crate::images::Assets;
use crate::input::{self, Answer, Event, Key, Mods, MouseButton};
pub use crate::toolbar::menu_face;
use crate::toolbar::{self, BarLook, Item, PopupLook};
use crate::widget::{MenuItem, PopupMenu, Shortcut, Toolbar};

/// How long the mouse rests on a submenu entry before it opens (`SPI_GETMENUSHOWDELAY`,
/// Windows' default).
pub const SUBMENU_DELAY: Duration = Duration::from_millis(400);

/// A toolbar of a dock.
///
/// Its geometry is fixed when it is made: `rect`, `items`, `toolbar` and `face` are private
/// and only `place` sets the rectangle (which drops the layout), so the layout computed on
/// first use always belongs to them.
pub struct Bar<'a> {
    toolbar: &'a Toolbar,
    /// The bar's row (one dock row high).
    rect: Rect,
    pub menu_bar: bool,
    /// Its visible items.
    items: Vec<Item>,
    /// The index in `toolbar.items` of each item.
    children: Vec<usize>,
    /// Its image list and caption placement, for the items of its submenus.
    view: toolbar::View,
    /// The font its items are measured with.
    face: Face,
    /// `toolbar::bar_layout` of `rect`, `items` and `face`, computed on first use.
    layout: std::cell::OnceCell<toolbar::BarLayout>,
}

impl<'a> Bar<'a> {
    pub fn name(&self) -> &str {
        &self.toolbar.name
    }

    /// The toolbar object it shows.
    pub fn toolbar(&self) -> &'a Toolbar {
        self.toolbar
    }

    /// The bar's row (one dock row high).
    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// Its visible items.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Moves it to `r`; its layout follows.
    fn place(&mut self, r: Rect) {
        self.rect = r;
        self.layout = std::cell::OnceCell::new();
    }

    pub fn item_rects(&self) -> &[Rect] {
        &self.layout().rects
    }

    /// Its items wrapped or cut off for the chevron.
    pub fn layout(&self) -> &toolbar::BarLayout {
        self.layout.get_or_init(|| {
            toolbar::bar_layout(self.rect, &self.items, &self.face, self.toolbar.shrink)
        })
    }

    /// The item at (`x`, `y`); separators and the chevron do not count.
    pub fn item_at(&self, x: i32, y: i32) -> Option<usize> {
        let i = self.item_rects().iter().position(|b| b.contains(x, y))?;
        (self.items[i] != Item::Separator).then_some(i)
    }

    /// Whether (`x`, `y`) is on its chevron.
    pub fn chevron_at(&self, x: i32, y: i32) -> bool {
        self.layout().chevron.contains(x, y)
    }

    /// The `i`-th visible item.
    pub fn item_obj(&self, i: usize) -> Option<&MenuItem> {
        self.children.get(i).map(|&c| &self.toolbar.items[c])
    }
}

/// The visible bars of a dock, in the dock's coordinates; their images from `assets`.
pub fn dock_bars<'a>(dock: &'a Control, face: &Face, assets: &Assets) -> Vec<Bar<'a>> {
    let mut bars: Vec<Bar<'a>> = dock
        .bars()
        .iter()
        .filter(|b| b.visible)
        .map(|tb| {
            let children: Vec<usize> =
                (0..tb.items.len()).filter(|&i| tb.items[i].visible).collect();
            let view = toolbar::View::of(tb, assets);
            let items: Vec<Item> =
                children.iter().map(|&i| toolbar::item(&tb.items[i], &view)).collect();
            let menu_bar = tb.menu_bar;
            Bar {
                toolbar: tb,
                rect: Rect::default(),
                menu_bar,
                items,
                children,
                view,
                face: face.clone(),
                layout: std::cell::OnceCell::new(),
            }
        })
        .collect();
    let refs: Vec<(&Toolbar, &[Item])> =
        bars.iter().map(|b| (b.toolbar, b.items.as_slice())).collect();
    let (rects, _) = toolbar::dock_layout(dock.rect.w, &refs, face);
    for (b, r) in bars.iter_mut().zip(rects) {
        b.place(r);
    }
    bars
}

/// The bars of a form in form coordinates, the font and the area popups must stay in.
pub struct Menus<'a> {
    pub bars: Vec<Bar<'a>>,
    /// The context menus of the form, wherever their owner put them.
    pub popups: Vec<&'a PopupMenu>,
    pub face: Face,
    /// Popups open within this rectangle; the form's client area.
    pub bounds: Rect,
    /// The image lists of the bars and menus.
    assets: std::rc::Rc<Assets>,
}

impl<'a> Menus<'a> {
    /// The bars of `root`; `fonts` as for [`menu_face`].
    pub fn new<'f>(root: &'a Control, fonts: impl Into<ScaledFonts<'f>>) -> Self {
        fn collect<'a>(
            c: &'a Control,
            x: i32,
            y: i32,
            face: &Face,
            assets: &Assets,
            out: &mut Vec<Bar<'a>>,
        ) {
            if matches!(c.kind, crate::widget::Kind::Dock(_)) {
                out.extend(dock_bars(c, face, assets).into_iter().map(|mut b| {
                    b.place(b.rect.offset(x + c.rect.x, y + c.rect.y));
                    b
                }));
            }
            for child in c.children.iter().filter(|c| c.visible) {
                collect(child, x + c.rect.x, y + c.rect.y, face, assets, out);
            }
        }
        fn popups<'a>(c: &'a Control, out: &mut Vec<&'a PopupMenu>) {
            out.extend(c.menus.iter());
            for child in &c.children {
                popups(child, out);
            }
        }
        let fonts = fonts.into();
        let face = menu_face(fonts);
        let assets = fonts.logical().assets();
        let mut bars = Vec::new();
        // The form's own rectangle is not an offset.
        for child in root.children.iter().filter(|c| c.visible) {
            collect(child, 0, 0, &face, &assets, &mut bars);
        }
        let mut menus = Vec::new();
        popups(root, &mut menus);
        let bounds = Rect::new(0, 0, root.rect.w, root.rect.h);
        Menus { bars, popups: menus, face, bounds, assets }
    }

    pub fn bar(&self, name: &str) -> Option<&Bar<'a>> {
        self.bars.iter().find(|b| b.name() == name)
    }

    /// The context menu component `name`.
    pub fn popup_menu(&self, name: &str) -> Option<&'a PopupMenu> {
        self.popups.iter().copied().find(|o| o.name == name)
    }

    /// The bar at (`x`, `y`) and its item there.
    fn hit(&self, x: i32, y: i32) -> Option<(&Bar<'a>, Option<usize>)> {
        let bar = self.bars.iter().find(|b| b.rect.contains(x, y))?;
        Some((bar, bar.item_at(x, y)))
    }

    /// The menu bar, if it has items.
    fn menu_bar(&self) -> Option<&Bar<'a>> {
        self.bars.iter().find(|b| b.menu_bar && !b.items.is_empty())
    }
}

/// An open popup menu.
#[derive(Debug, Clone, PartialEq)]
struct Popup {
    /// Child indices from the bar's object to the submenu object whose items it shows.
    path: Vec<usize>,
    rect: Rect,
    /// The bar button it hangs from; empty for submenus.
    parent: Rect,
    selected: Option<usize>,
    by_mouse: bool,
    /// The entry whose submenu is open.
    child: Option<usize>,
    /// Opened to the left of its parent entry; deeper submenus follow.
    opposite: bool,
    /// Access keys underlined although keyboard cues are off.
    cues: bool,
    /// When the submenu timer fires.
    timer: Option<Instant>,
    /// The menu of the bar's chevron: the items that do not fit on the bar (`path` is empty).
    chevron: bool,
}

/// The entries of a popup: visible items without leading, trailing and double separators,
/// with their index in `items`; images from `view` (the image list of the bar or context menu
/// the popup belongs to).
fn popup_entries(items: &[MenuItem], view: &toolbar::View) -> (Vec<usize>, Vec<Item>) {
    let list: Vec<usize> = (0..items.len()).filter(|&i| items[i].visible).collect();
    entries_of(items, list, view)
}

/// The entries of `list` (indices into `items`) without leading, trailing and double
/// separators.
fn entries_of(
    items: &[MenuItem],
    mut list: Vec<usize>,
    view: &toolbar::View,
) -> (Vec<usize>, Vec<Item>) {
    let sep = |i: usize| items[i].separator;
    while list.first().is_some_and(|&i| sep(i)) {
        list.remove(0);
    }
    while list.last().is_some_and(|&i| sep(i)) {
        list.pop();
    }
    for k in (1..list.len()).rev() {
        if sep(list[k]) && sep(list[k - 1]) {
            list.remove(k);
        }
    }
    let entries = list.iter().map(|&i| toolbar::item(&items[i], view)).collect();
    (list, entries)
}

/// Whether a submenu has visible items other than separators.
fn has_visible_children(items: &[MenuItem]) -> bool {
    items.iter().any(|c| c.visible && !c.separator)
}

fn is_submenu(item: &Item) -> bool {
    matches!(item, Item::Button { submenu: true, .. })
}

fn is_enabled(item: &Item) -> bool {
    matches!(item, Item::Button { enabled: true, .. })
}

/// The access key of an item (upper case).
fn accelerator(item: &Item) -> Option<char> {
    let Item::Button { caption, .. } = item else { return None };
    let (text, i) = crate::theme::parse_accel(caption);
    text.chars().nth(i?).map(upper)
}

fn upper(c: char) -> char {
    c.to_uppercase().next().unwrap_or(c)
}

/// Next index after `from` in direction `step` (cyclic) for which `ok` holds; `from`
/// may be -1 or `n`.
fn next_index(n: usize, from: isize, step: isize, ok: impl Fn(usize) -> bool) -> Option<usize> {
    let n = n as isize;
    let mut i = from;
    for _ in 0..n {
        i += step;
        if i < 0 {
            i = n - 1;
        }
        if i >= n {
            i = 0;
        }
        if ok(i as usize) {
            return Some(i as usize);
        }
    }
    None
}

/// What a menu loop shows.
#[derive(Debug, Clone)]
enum Source {
    /// The menus of a bar, by name.
    Bar(String),
    /// A context menu (of the form, or one built at run time). Shared and never changed while
    /// the loop runs, so the copy a handler compares against costs no deep clone.
    Popup(Rc<PopupMenu>),
}

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Source::Bar(a), Source::Bar(b)) => a == b,
            // the same menu object needs no item-by-item comparison
            (Source::Popup(a), Source::Popup(b)) => Rc::ptr_eq(a, b) || a == b,
            _ => false,
        }
    }
}

/// The modal menu loop of one bar or context menu.
#[derive(Debug, Clone, PartialEq)]
struct Loop {
    source: Source,
    /// The bar item whose popup is open.
    open: Option<usize>,
    /// The chevron's menu is open.
    chevron: bool,
    /// The bar item selected with the keyboard.
    selected: Option<usize>,
    /// Open popups, the topmost last.
    popups: Vec<Popup>,
    /// Operated with the keyboard: access keys underlined.
    keyboard: bool,
    mouse_start: (i32, i32),
    last_mouse: (i32, i32),
    mouse_moved: bool,
    quit: bool,
    click: Option<String>,
}

/// What loop operations need: the bar (none for a context menu), the items the popup paths
/// start from with their images, the font and the bounds.
struct Ctx<'m, 'a> {
    bar: Option<&'m Bar<'a>>,
    root: &'m [MenuItem],
    view: toolbar::View,
    face: &'m Face,
    bounds: Rect,
}

impl<'m> Ctx<'m, '_> {
    fn of_bar(bar: &'m Bar<'_>, face: &'m Face, bounds: Rect) -> Ctx<'m, 'm> {
        Ctx { bar: Some(bar), root: &bar.toolbar.items, view: bar.view.clone(), face, bounds }
    }

    fn of_menu(menu: &'m PopupMenu, m: &'m Menus) -> Ctx<'m, 'm> {
        let view = toolbar::View::of_menu(menu, &m.assets);
        Ctx { bar: None, root: &menu.items, view, face: &m.face, bounds: m.bounds }
    }

    /// The items of the submenu at `path` (indices from the bar's or context menu's items).
    fn obj(&self, path: &[usize]) -> Option<&'m [MenuItem]> {
        let mut o = self.root;
        for &i in path {
            o = o.get(i)?.submenu.as_deref()?;
        }
        Some(o)
    }

    fn entries(&self, p: &Popup) -> (Vec<usize>, Vec<Item>) {
        if p.chevron {
            return self.chevron_entries();
        }
        self.obj(&p.path).map(|o| popup_entries(o, &self.view)).unwrap_or_default()
    }

    /// The entries of the chevron's menu: the bar's items that do not fit.
    fn chevron_entries(&self) -> (Vec<usize>, Vec<Item>) {
        let Some(bar) = self.bar else { return Default::default() };
        let hidden = bar.layout().hidden.iter().map(|&i| bar.children[i]).collect();
        entries_of(self.root, hidden, &self.view)
    }
}

impl Loop {
    fn new(source: Source, keyboard: bool, x: i32, y: i32) -> Loop {
        Loop {
            source,
            open: None,
            chevron: false,
            selected: None,
            popups: Vec::new(),
            keyboard,
            mouse_start: (x, y),
            last_mouse: (x, y),
            mouse_moved: false,
            quit: false,
            click: None,
        }
    }

    /// Nothing to show: the loop ends at once.
    fn is_empty(&self) -> bool {
        self.popups.is_empty() && self.open.is_none() && self.selected.is_none()
    }

    fn close_from(&mut self, level: usize) {
        self.popups.truncate(level);
        if level > 0
            && let Some(p) = self.popups.get_mut(level - 1)
        {
            p.child = None;
        }
    }

    /// `add_popup`; `chevron`: the chevron's menu, below the chevron at `anchor`.
    fn add_popup(
        &mut self,
        c: &Ctx,
        parent: Option<usize>,
        path: Vec<usize>,
        anchor: Rect,
        chevron: bool,
    ) {
        let items = if chevron {
            c.chevron_entries().1
        } else {
            let Some(obj) = c.obj(&path) else { return };
            popup_entries(obj, &c.view).1
        };
        let (w, h) = toolbar::popup_size(&items, c.face, chevron);
        let a = c.bounds;
        let mut opposite = parent.is_some_and(|p| self.popups[p].opposite);
        let point = parent.is_none() && anchor.is_empty();
        let (mut x, mut y);
        if point {
            // one pixel up and to the left, calculated with width and height reduced by one;
            // up if it does not fit below, to the left if it does not fit on the right
            let (w, h) = (w - 1, h - 1);
            x = anchor.x - 1;
            y = anchor.y - 1;
            if y + h > a.bottom() && anchor.y - h >= a.y {
                y = anchor.y - h;
            }
            if y + h > a.bottom() {
                y = a.bottom() - h;
            }
            if x + w > a.right() {
                x -= w;
            }
        } else if parent.is_some() {
            // at the right edge of the entry; if it does not fit, to the left, and deeper
            // submenus follow that direction until space runs out
            if opposite && anchor.x - w < a.x {
                opposite = false;
            }
            if !opposite && anchor.right() + w > a.right() {
                opposite = true;
            }
            x = if opposite { anchor.x - w } else { anchor.right() };
            y = anchor.y;
            if y + h > a.bottom() {
                y = a.bottom() - h;
            }
        } else {
            x = anchor.x;
            y = anchor.bottom() - 1;
            if y + h > a.bottom() {
                y = anchor.y - h + 1;
            }
            if x + w > a.right() {
                x = a.right() - w;
            }
        }
        x = x.max(a.x);
        y = y.max(a.y);
        self.popups.push(Popup {
            path,
            rect: Rect::new(x, y, w, h),
            parent: if parent.is_none() { anchor } else { Rect::default() },
            selected: None,
            by_mouse: false,
            child: None,
            opposite,
            cues: self.keyboard,
            timer: None,
            chevron,
        });
    }

    /// Opens the chevron's menu below it (`OpenChevron`).
    fn open_chevron(&mut self, c: &Ctx) {
        self.close_from(0);
        self.open = None;
        self.selected = None;
        let Some(bar) = c.bar else { return };
        let anchor = bar.layout().chevron;
        if anchor.is_empty() || c.chevron_entries().0.is_empty() {
            return;
        }
        self.chevron = true;
        self.add_popup(c, None, Vec::new(), anchor, true);
    }

    /// Selects an entry; with the mouse the submenu timer starts.
    fn select(&mut self, level: usize, index: Option<usize>, by_mouse: bool) {
        let p = &mut self.popups[level];
        if p.selected == index && p.by_mouse == by_mouse {
            return;
        }
        p.selected = index;
        p.by_mouse = by_mouse;
        p.timer = by_mouse.then(|| Instant::now() + SUBMENU_DELAY);
    }

    /// Selects the next entry that is not a separator (disabled ones are selectable).
    fn select_step(&mut self, c: &Ctx, level: usize, from: isize, step: isize) {
        let (_, items) = c.entries(&self.popups[level]);
        let next = next_index(items.len(), from, step, |i| items[i] != Item::Separator);
        let index = next.or_else(|| usize::try_from(from).ok().filter(|&i| i < items.len()));
        self.select(level, index, false);
    }

    fn top(&self) -> Option<usize> {
        self.popups.len().checked_sub(1)
    }

    /// Selects a bar item and opens its menu if it has one.
    fn open_bar_item(&mut self, c: &Ctx, e: Option<usize>, by_keyboard: bool) {
        self.close_from(0);
        self.open = None;
        self.chevron = false;
        self.selected = e;
        if by_keyboard {
            self.keyboard = true;
        }
        let (Some(e), Some(bar)) = (e, c.bar) else { return };
        let (Some(item), Some(obj)) = (bar.items.get(e), bar.item_obj(e)) else { return };
        // an item behind the chevron (reached by its access key) has no place on the bar: the
        // chevron's menu opens, and from its entry the item's menu
        if bar.layout().hidden.contains(&e) {
            self.open_chevron(c);
            let entry = c.chevron_entries().0.iter().position(|&i| i == bar.children[e]);
            if let Some(k) = entry.filter(|_| !self.popups.is_empty()) {
                self.select(0, Some(k), false);
                self.open_submenu(c, 0, k, by_keyboard);
            }
            return;
        }
        if is_submenu(item)
            && is_enabled(item)
            && has_visible_children(obj.submenu.as_deref().unwrap_or_default())
        {
            self.open = Some(e);
            self.selected = None;
            let anchor = bar.item_rects()[e];
            self.add_popup(c, None, vec![bar.children[e]], anchor, false);
            if by_keyboard {
                self.select_step(c, 0, -1, 1);
            }
        }
    }

    fn open_submenu(&mut self, c: &Ctx, level: usize, index: usize, by_keyboard: bool) {
        let (children, items) = c.entries(&self.popups[level]);
        let Some(item) = items.get(index) else { return };
        let mut path = self.popups[level].path.clone();
        path.push(children[index]);
        if !is_submenu(item) || !is_enabled(item) || !c.obj(&path).is_some_and(has_visible_children)
        {
            return;
        }
        if self.popups[level].child == Some(index) && level + 1 < self.popups.len() {
            if by_keyboard && self.popups[level + 1].selected.is_none() {
                self.select_step(c, level + 1, -1, 1);
            }
            return;
        }
        self.close_from(level + 1);
        self.popups[level].child = Some(index);
        let p = &self.popups[level];
        let anchor = toolbar::popup_item_rects(p.rect, &items, c.face, p.chevron)[index];
        self.add_popup(c, Some(level), path, anchor, false);
        if by_keyboard {
            self.select_step(c, level + 1, -1, 1);
        }
    }

    /// An entry chosen with a click, Enter or its access key.
    fn choose_item(&mut self, c: &Ctx, level: usize, index: usize, by_keyboard: bool) {
        let (_, items) = c.entries(&self.popups[level]);
        let Some(item) = items.get(index) else { return };
        if !is_enabled(item) {
            return;
        }
        if is_submenu(item) {
            self.open_submenu(c, level, index, by_keyboard);
        } else if let Item::Button { name, .. } = item {
            self.click = Some(name.clone());
            self.quit = true;
        }
    }

    /// A bar item chosen with Enter or its access key.
    fn choose_bar_item(&mut self, c: &Ctx, e: usize) {
        let Some(item) = c.bar.and_then(|b| b.items.get(e)) else { return };
        if is_submenu(item) {
            self.open_bar_item(c, Some(e), true);
        } else if let Item::Button { enabled: true, name, .. } = item {
            self.click = Some(name.clone());
            self.quit = true;
        }
    }

    /// The mouse rested on an entry: open its submenu or close the other one.
    fn timer(&mut self, c: &Ctx, level: usize) {
        let p = &self.popups[level];
        let (_, items) = c.entries(p);
        match p.selected {
            Some(s) if items.get(s).is_some_and(is_submenu) => {
                if p.child != Some(s) {
                    self.open_submenu(c, level, s, false);
                }
            }
            s => {
                if p.child.is_some() && s != p.child {
                    self.close_from(level + 1);
                }
            }
        }
    }

    fn window_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.popups.len()).rev().find(|&l| self.popups[l].rect.contains(x, y))
    }

    fn entry_at(&self, c: &Ctx, level: usize, x: i32, y: i32) -> Option<usize> {
        let (_, items) = c.entries(&self.popups[level]);
        let p = &self.popups[level];
        toolbar::popup_item_at(p.rect, &items, c.face, p.chevron, x, y)
    }

    fn bar_hit(&self, c: &Ctx, x: i32, y: i32) -> Option<Option<usize>> {
        let bar = c.bar?;
        bar.rect.contains(x, y).then(|| bar.item_at(x, y))
    }

    /// Whether bar item `e` opens a menu.
    fn bar_submenu(c: &Ctx, e: usize) -> bool {
        c.bar.and_then(|b| b.items.get(e)).is_some_and(is_submenu)
    }

    fn mouse_moved(&mut self, c: &Ctx, x: i32, y: i32) {
        // moves without movement must not overwrite the keyboard selection
        if (x, y) == self.last_mouse {
            return;
        }
        self.last_mouse = (x, y);
        if (x, y) != self.mouse_start {
            self.mouse_moved = true;
        }
        if let Some(level) = self.window_at(x, y) {
            let i = self.entry_at(c, level, x, y).or(self.popups[level].child);
            self.select(level, i, true);
        } else if let Some(e) = self.bar_hit(c, x, y) {
            if !self.popups.is_empty() && self.open.is_some() {
                // another menu of the bar
                if let Some(e) = e.filter(|&e| Some(e) != self.open && Loop::bar_submenu(c, e)) {
                    self.open_bar_item(c, Some(e), false);
                }
            } else if self.popups.is_empty() && e.is_some() && e != self.selected {
                self.selected = e;
            }
        } else if let Some(top) = self.top() {
            // outside: nothing selected in the lowest popup without an open submenu
            if self.popups[top].child.is_none() && self.popups[top].by_mouse {
                self.select(top, None, true);
            }
        }
    }

    fn mouse_pressed(&mut self, c: &Ctx, x: i32, y: i32) {
        self.mouse_moved = true;
        if let Some(level) = self.window_at(x, y) {
            if let Some(i) = self.entry_at(c, level, x, y) {
                self.open_submenu(c, level, i, false);
            }
        } else if let Some(e) = self
            .bar_hit(c, x, y)
            .flatten()
            .filter(|&e| Loop::bar_submenu(c, e) && Some(e) != self.open)
        {
            self.open_bar_item(c, Some(e), false);
        } else {
            // a click on the open item or outside closes the menu
            self.quit = true;
        }
    }

    /// The release of the click that opened the menu chooses nothing.
    fn mouse_released(&mut self, c: &Ctx, x: i32, y: i32) {
        if !self.mouse_moved {
            return;
        }
        if let Some(level) = self.window_at(x, y)
            && let Some(i) = self.entry_at(c, level, x, y)
        {
            self.choose_item(c, level, i, false);
        }
    }

    /// Left and right in the bar, over the items on it (not those behind the chevron); an
    /// open menu moves along. With the chevron's menu open only the selection on the bar
    /// moves, and the menu stays (`SwitchToolbar`).
    fn switch_bar(&mut self, c: &Ctx, step: isize) {
        let Some(bar) = c.bar else { return };
        let items = &bar.items;
        let hidden = &bar.layout().hidden;
        let next = |from: Option<usize>| {
            next_index(items.len(), from.map_or(-1, |i| i as isize), step, |i| {
                items[i] != Item::Separator && !hidden.contains(&i)
            })
        };
        if self.open.is_some() {
            if let Some(e) = next(self.open) {
                self.open_bar_item(c, Some(e), true);
            }
        } else if let Some(e) = next(self.selected) {
            self.selected = Some(e);
        }
    }

    /// A key in menu mode; false for keys it does not use.
    fn handle_key(&mut self, c: &Ctx, key: Key) -> bool {
        let top = self.top();
        self.keyboard = true;
        let selected = |l: &Loop, t: usize| l.popups[t].selected.map_or(-1, |s| s as isize);
        match key {
            Key::Escape => {
                if self.popups.len() > 1 {
                    self.close_from(self.popups.len() - 1);
                } else if self.popups.len() == 1 && self.open.is_some() {
                    // back to the bar, the item stays selected
                    let e = self.open;
                    self.close_from(0);
                    self.open = None;
                    self.selected = e;
                } else {
                    self.quit = true;
                }
            }
            Key::F(10) => self.quit = true,
            Key::Up => {
                if let Some(t) = top {
                    self.select_step(c, t, selected(self, t), -1);
                }
            }
            Key::Down => {
                if let Some(t) = top {
                    self.select_step(c, t, selected(self, t), 1);
                } else if self.selected.is_some() {
                    self.open_bar_item(c, self.selected, true);
                }
            }
            Key::Home => {
                if let Some(t) = top {
                    self.select_step(c, t, -1, 1);
                }
            }
            Key::End => {
                if let Some(t) = top {
                    let n = c.entries(&self.popups[t]).1.len();
                    self.select_step(c, t, n as isize, -1);
                }
            }
            Key::Right => {
                let sub = top.and_then(|t| {
                    let s = self.popups[t].selected?;
                    let (_, items) = c.entries(&self.popups[t]);
                    items.get(s).filter(|i| is_submenu(i) && is_enabled(i)).map(|_| (t, s))
                });
                match sub {
                    Some((t, s)) => self.open_submenu(c, t, s, true),
                    None => self.switch_bar(c, 1),
                }
            }
            Key::Left => {
                if self.popups.len() > 1 {
                    self.close_from(self.popups.len() - 1);
                } else {
                    self.switch_bar(c, -1);
                }
            }
            Key::Enter | Key::Space => {
                if let Some(t) = top {
                    if let Some(s) = self.popups[t].selected {
                        self.choose_item(c, t, s, true);
                    }
                } else if let Some(e) = self.selected {
                    self.choose_bar_item(c, e);
                }
            }
            _ => return false,
        }
        true
    }

    /// An access key. With one match the entry is chosen, with several the next
    /// one is selected.
    fn handle_char(&mut self, c: &Ctx, ch: char) {
        if ch <= ' ' {
            return;
        }
        let b = upper(ch);
        if let Some(t) = self.top() {
            let (_, items) = c.entries(&self.popups[t]);
            let found: Vec<usize> =
                (0..items.len()).filter(|&i| accelerator(&items[i]) == Some(b)).collect();
            match found[..] {
                [] => {}
                [one] => {
                    self.select(t, Some(one), false);
                    self.choose_item(c, t, one, true);
                }
                _ => {
                    let sel = self.popups[t].selected;
                    let next = found
                        .iter()
                        .copied()
                        .find(|&i| sel.is_none_or(|s| i > s))
                        .unwrap_or(found[0]);
                    self.select(t, Some(next), false);
                }
            }
        } else if let Some(e) = c.bar.and_then(|bar| search_accelerator(bar, b)) {
            self.choose_bar_item(c, e);
        }
    }
}

/// The enabled bar item with this access key (upper case).
fn search_accelerator(bar: &Bar, b: char) -> Option<usize> {
    bar.items.iter().position(|i| is_enabled(i) && accelerator(i) == Some(b))
}

/// The shortcut of a key with modifiers; `None` for keys that cannot be shortcuts.
pub fn shortcut_code(key: Key, mods: Mods) -> Option<Shortcut> {
    let vk: u16 = match key {
        Key::Tab => 0x09,
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Space => 0x20,
        Key::Backspace => 0x08,
        Key::Delete => 0x2E,
        Key::Insert => 0x2D,
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::F(n @ 1..=24) => 0x6F + n as u16,
        Key::Char(c) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u16,
        _ => return None,
    };
    Some(Shortcut::new(vk, mods))
}

/// The enabled, visible item (not a submenu) of a bar or its menus with this shortcut.
fn bar_shortcut(items: &[MenuItem], code: Shortcut) -> Option<String> {
    for c in items.iter().filter(|c| c.visible) {
        if c.shortcut == Some(code) && c.enabled && c.submenu.is_none() {
            return Some(c.name.clone());
        }
        if let Some(sub) = &c.submenu
            && let Some(n) = bar_shortcut(sub, code)
        {
            return Some(n);
        }
    }
    None
}

/// A menu as it is open: its entries, separators among them, and where they are.
#[derive(Debug, Clone)]
pub struct OpenMenu<'a> {
    pub rect: Rect,
    pub entries: Vec<(Rect, &'a MenuItem)>,
    pub selected: Option<usize>,
}

/// Menu and toolbar state of a form.
///
/// The handlers report a repaint when the state differs from a copy taken before: exactly
/// when something changed, also where a field is set to the value it had. The copy is cheap
/// (names, popup positions; a context menu is shared through its `Rc` and compared by
/// pointer first).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuState {
    /// Bar and item under the mouse, outside menu mode.
    hot: Option<(String, usize)>,
    /// The bar whose chevron is under the mouse, outside menu mode.
    hot_chevron: Option<String>,
    /// Toolbar button pressed with the left button.
    pressed: Option<(String, usize)>,
    /// The running menu loop.
    lp: Option<Loop>,
    /// Alt is held: access keys underlined.
    alt_held: bool,
}

impl MenuState {
    pub fn new() -> Self {
        MenuState::default()
    }

    /// A menu is open or the menu bar is in menu mode: all input goes to the menus.
    pub fn is_active(&self) -> bool {
        self.lp.is_some()
    }

    /// The rectangle of entry `index` of the open popup `level` (0: the first one), in the
    /// coordinates of the form; `None` when there is no such popup.
    pub fn entry_rect(&self, m: &Menus, level: usize, index: usize) -> Option<Rect> {
        let lp = self.lp.as_ref()?;
        let c = match &lp.source {
            Source::Bar(name) => Ctx::of_bar(m.bar(name)?, &m.face, m.bounds),
            Source::Popup(menu) => Ctx::of_menu(menu, m),
        };
        let popup = lp.popups.get(level)?;
        let (_, items) = c.entries(popup);
        toolbar::popup_item_rects(popup.rect, &items, &m.face, popup.chevron).get(index).copied()
    }

    /// Runs `f` on the loop with its bar or context menu; ends the loop when it quits (or its
    /// bar is gone).
    fn with_loop(&mut self, m: &Menus, f: impl FnOnce(&mut Loop, &Ctx)) -> Vec<Event> {
        let Some(lp) = self.lp.as_mut() else { return Vec::new() };
        // the source is moved out while `f` changes the loop
        let source = std::mem::replace(&mut lp.source, Source::Bar(String::new()));
        match &source {
            Source::Bar(name) => match m.bar(name) {
                Some(bar) => f(lp, &Ctx::of_bar(bar, &m.face, m.bounds)),
                None => lp.quit = true,
            },
            Source::Popup(menu) => f(lp, &Ctx::of_menu(menu, m)),
        }
        lp.source = source;
        if lp.quit || lp.is_empty() {
            let click = lp.click.take();
            self.end();
            return click.map(|n| Event::Click(input::Source::named(n))).into_iter().collect();
        }
        Vec::new()
    }

    /// Destroys the loop: nothing open, hot or pressed.
    fn end(&mut self) {
        self.lp = None;
        self.hot = None;
        self.hot_chevron = None;
        self.pressed = None;
    }

    /// Starts menu mode on `bar` and runs `f`.
    fn start(
        &mut self,
        m: &Menus,
        bar: &str,
        keyboard: bool,
        (x, y): (i32, i32),
        f: impl FnOnce(&mut Loop, &Ctx),
    ) -> Vec<Event> {
        self.hot = None;
        self.pressed = None;
        self.lp = Some(Loop::new(Source::Bar(bar.to_string()), keyboard, x, y));
        self.with_loop(m, f)
    }

    /// Opens the context menu `name` of the form (see `Menus::popup_menu`) at (`x`, `y`): its
    /// top left corner
    /// at the point, flipped up or to the left where it would leave the bounds. Keyboard and
    /// mouse then work as in the submenus of the menu bar; a chosen item is reported as
    /// `Event::Click` with its name. False if there is no such menu or it has no visible items.
    pub fn popup(&mut self, m: &Menus, name: &str, x: i32, y: i32) -> bool {
        match m.popup_menu(name) {
            Some(menu) => self.popup_object(m, menu.clone(), x, y, false),
            None => false,
        }
    }

    /// Opens a context menu built by the program. `keyboard`: opened with Shift+F10 or the
    /// menu key (access keys underlined). Does nothing while a menu is open.
    pub fn popup_object(
        &mut self,
        m: &Menus,
        menu: PopupMenu,
        x: i32,
        y: i32,
        keyboard: bool,
    ) -> bool {
        if self.is_active() || !has_visible_children(&menu.items) {
            return false;
        }
        self.hot = None;
        self.pressed = None;
        let start = if keyboard { (i32::MIN, i32::MIN) } else { (x, y) };
        self.lp = Some(Loop::new(Source::Popup(Rc::new(menu)), keyboard, start.0, start.1));
        self.with_loop(m, |lp, c| lp.add_popup(c, None, Vec::new(), Rect::new(x, y, 0, 0), false));
        self.is_active()
    }

    /// A context menu (not a bar's menu) is open.
    pub fn is_popup(&self) -> bool {
        self.lp.as_ref().is_some_and(|lp| matches!(lp.source, Source::Popup(_)))
    }

    fn answer(&self, before: &MenuState, handled: bool, events: Vec<Event>) -> Answer {
        Answer { handled, repaint: self != before, events }
    }

    /// Closes all menus and leaves menu mode; returns whether to repaint.
    pub fn close(&mut self) -> bool {
        let before = self.clone();
        self.end();
        self.alt_held = false;
        *self != before
    }

    /// Opens the menu of the bar item `name` as a click does (for tests and screenshots).
    pub fn open_menu(&mut self, m: &Menus, name: &str) -> bool {
        self.open_bar_menu(m, name, false)
    }

    /// Opens the menu of the bar item `name` as the keys do (F10 and the arrow keys): its
    /// first entry selected, the keys at work in it. False if it has no menu to show.
    pub fn open_menu_by_keyboard(&mut self, m: &Menus, name: &str) -> bool {
        self.open_bar_menu(m, name, true)
    }

    fn open_bar_menu(&mut self, m: &Menus, name: &str, keyboard: bool) -> bool {
        let found = m.bars.iter().find_map(|b| {
            let e = (0..b.items.len()).find(|&i| b.item_obj(i).is_some_and(|o| o.name == name))?;
            Some((b.name().to_string(), e))
        });
        let Some((bar, e)) = found else { return false };
        let r = m.bar(&bar).unwrap().item_rects()[e];
        self.start(m, &bar, keyboard, (r.x, r.y), |lp, c| lp.open_bar_item(c, Some(e), keyboard));
        let open = self.lp.as_ref().is_some_and(|lp| !lp.popups.is_empty());
        if !open {
            self.end();
        }
        open
    }

    pub fn mouse_move(&mut self, m: &Menus, x: i32, y: i32) -> Answer {
        let before = self.clone();
        if self.is_active() {
            let events = self.with_loop(m, |lp, c| lp.mouse_moved(c, x, y));
            return self.answer(&before, true, events);
        }
        let handled;
        if let Some((bar, _)) = &self.pressed {
            // the bar has the mouse captured
            let item = m.bar(bar).and_then(|b| b.item_at(x, y));
            self.hot = item.map(|i| (bar.clone(), i));
            handled = true;
        } else {
            let hit = m.hit(x, y);
            handled = hit.is_some();
            self.hot_chevron =
                hit.filter(|(b, _)| b.chevron_at(x, y)).map(|(b, _)| b.name().to_string());
            self.hot = hit.and_then(|(b, i)| Some((b.name().to_string(), i?)));
        }
        self.answer(&before, handled, Vec::new())
    }

    /// The mouse left the window; returns whether to repaint.
    pub fn mouse_leave(&mut self) -> bool {
        if self.is_active() {
            return false;
        }
        self.hot_chevron.take().is_some() | self.hot.take().is_some()
    }

    pub fn mouse_down(&mut self, m: &Menus, x: i32, y: i32, button: MouseButton) -> Answer {
        let before = self.clone();
        if self.is_active() {
            let events = self.with_loop(m, |lp, c| lp.mouse_pressed(c, x, y));
            return self.answer(&before, true, events);
        }
        let Some((bar, e)) = m.hit(x, y) else { return Answer::default() };
        let mut events = Vec::new();
        // the chevron opens the menu of the items that do not fit
        if button == MouseButton::Left && bar.chevron_at(x, y) {
            let name = bar.name().to_string();
            events = self.start(m, &name, false, (x, y), |lp, c| lp.open_chevron(c));
            return self.answer(&before, true, events);
        }
        if let (MouseButton::Left, Some(e)) = (button, e) {
            let name = bar.name().to_string();
            if is_submenu(&bar.items[e]) {
                events = self
                    .start(m, &name, false, (x, y), |lp, c| lp.open_bar_item(c, Some(e), false));
            } else if is_enabled(&bar.items[e]) {
                self.pressed = Some((name.clone(), e));
                self.hot = Some((name, e));
            }
        }
        self.answer(&before, true, events)
    }

    pub fn mouse_up(&mut self, m: &Menus, x: i32, y: i32, button: MouseButton) -> Answer {
        let before = self.clone();
        if self.is_active() {
            let mut events = Vec::new();
            if button != MouseButton::Middle {
                events = self.with_loop(m, |lp, c| lp.mouse_released(c, x, y));
            }
            return self.answer(&before, true, events);
        }
        if button != MouseButton::Left {
            return Answer { handled: m.hit(x, y).is_some(), ..Answer::default() };
        }
        let Some((bar, e)) = self.pressed.take() else {
            return Answer { handled: m.hit(x, y).is_some(), ..Answer::default() };
        };
        let mut events = Vec::new();
        if let Some(b) = m.bar(&bar)
            && b.item_at(x, y) == Some(e)
            && let Some(Item::Button { name, enabled: true, .. }) = b.items.get(e)
        {
            events.push(Event::Click(input::Source::named(name.clone())));
        }
        self.answer(&before, true, events)
    }

    /// A key pressed. In menu mode every key belongs to the menus. Otherwise F10 enters menu
    /// mode, Alt+letter opens a menu of the menu bar, and shortcuts of menu
    /// items fire their `Click`.
    pub fn key_down(&mut self, m: &Menus, key: Key, mods: Mods) -> Answer {
        let before = self.clone();
        if self.is_active() {
            let events = self.with_loop(m, |lp, c| match key {
                // WM_SYSCHAR
                Key::Char(ch) if mods.alt && !mods.ctrl => lp.handle_char(c, ch),
                Key::Char(_) => {}
                _ => {
                    lp.handle_key(c, key);
                }
            });
            return self.answer(&before, true, events);
        }
        if key == Key::F(10) && !mods.shift && !mods.ctrl && !mods.alt {
            return self.keyboard_mode(m);
        }
        if let (Key::Char(ch), true, false) = (key, mods.alt, mods.ctrl) {
            // Alt+letter: first bars with `process_shortcuts`, then the menu bar
            let code = shortcut_code(Key::Char(upper(ch)), Mods { alt: true, ..Mods::default() });
            let hit = code.and_then(|k| {
                m.bars
                    .iter()
                    .filter(|b| b.toolbar.process_shortcuts)
                    .find_map(|b| bar_shortcut(&b.toolbar.items, k))
            });
            if let Some(name) = hit {
                return self.answer(&before, true, vec![Event::Click(input::Source::named(name))]);
            }
            if let Some(bar) = m.menu_bar()
                && let Some(e) = search_accelerator(bar, upper(ch))
            {
                let events = if is_submenu(&bar.items[e]) {
                    let name = bar.name().to_string();
                    self.start(m, &name, true, (i32::MIN, i32::MIN), |lp, c| {
                        lp.open_bar_item(c, Some(e), true)
                    })
                } else if let Item::Button { name, .. } = &bar.items[e] {
                    vec![Event::Click(input::Source::named(name.clone()))]
                } else {
                    Vec::new()
                };
                return self.answer(&before, true, events);
            }
        }
        match self.shortcut(m, key, mods) {
            Some(name) => {
                self.answer(&before, true, vec![Event::Click(input::Source::named(name))])
            }
            None => Answer::default(),
        }
    }

    /// Text typed: access keys of the open menu or the menu bar in menu mode.
    pub fn text(&mut self, m: &Menus, text: &str) -> Answer {
        let before = self.clone();
        if !self.is_active() {
            return Answer::default();
        }
        let mut events = Vec::new();
        for ch in text.chars() {
            if !self.is_active() {
                break;
            }
            events.extend(self.with_loop(m, |lp, c| lp.handle_char(c, ch)));
        }
        self.answer(&before, true, events)
    }

    /// Alt pressed and released without another key (`SC_KEYMENU`): enters menu mode on the
    /// menu bar, or leaves it.
    pub fn alt_tap(&mut self, m: &Menus) -> Answer {
        let before = self.clone();
        if self.is_active() {
            let events = self.with_loop(m, |lp, _| lp.quit = true);
            return self.answer(&before, true, events);
        }
        self.keyboard_mode(m).and_repaint(before != *self)
    }

    /// Keyboard mode: the first item of the menu bar is selected, no menu is open.
    fn keyboard_mode(&mut self, m: &Menus) -> Answer {
        let before = self.clone();
        let Some(bar) = m.menu_bar() else { return Answer::default() };
        let name = bar.name().to_string();
        let events = self.start(m, &name, true, (i32::MIN, i32::MIN), |lp, c| {
            let items = c.bar.map(|b| &b.items[..]).unwrap_or_default();
            lp.selected = next_index(items.len(), -1, 1, |i| items[i] != Item::Separator);
        });
        self.answer(&before, true, events)
    }

    /// Alt held or released: access keys are underlined while it is held. Returns whether
    /// to repaint.
    pub fn set_alt_held(&mut self, held: bool) -> bool {
        std::mem::replace(&mut self.alt_held, held) != held
    }

    /// When `tick` must be called next (the submenu timer), if at all.
    pub fn deadline(&self) -> Option<Instant> {
        self.lp.as_ref()?.popups.iter().filter_map(|p| p.timer).min()
    }

    /// Runs the submenu timers due at `now`; returns whether to repaint.
    pub fn tick(&mut self, m: &Menus, now: Instant) -> bool {
        let before = self.clone();
        let mut level = 0;
        while let Some(lp) = self.lp.as_mut() {
            let Some(p) = lp.popups.get_mut(level) else { break };
            if p.timer.is_some_and(|t| t <= now) {
                p.timer = None;
                self.with_loop(m, |lp, c| lp.timer(c, level));
            }
            level += 1;
        }
        *self != before
    }

    /// The menu item whose shortcut matches the key (searched in all bars and their menus,
    /// enabled items only); its `Click` is due.
    pub fn shortcut(&self, m: &Menus, key: Key, mods: Mods) -> Option<String> {
        let code = shortcut_code(key, mods)?;
        m.bars.iter().find_map(|b| bar_shortcut(&b.toolbar.items, code))
    }

    /// How the bar `name` is to be painted (`toolbar::paint_bar`).
    pub fn bar_look(&self, name: &str) -> BarLook {
        let mine =
            |s: &Option<(String, usize)>| s.as_ref().filter(|(b, _)| b == name).map(|(_, i)| *i);
        let mut look = BarLook {
            hot: mine(&self.hot),
            pressed: mine(&self.pressed),
            cues: self.alt_held,
            chevron_hot: self.hot_chevron.as_ref().is_some_and(|b| b == name),
            ..BarLook::default()
        };
        if let Some(lp) =
            self.lp.as_ref().filter(|lp| matches!(&lp.source, Source::Bar(b) if b == name))
        {
            look.open = lp.open;
            look.chevron_open = lp.chevron;
            look.keyboard = lp.selected;
            look.cues |= lp.keyboard;
        }
        look
    }

    /// Paints the open popups over the form (form coordinates).
    pub fn paint_popups(&self, m: &Menus, bmp: &mut Bitmap) {
        let Some(lp) = &self.lp else { return };
        let c = match &lp.source {
            Source::Bar(name) => {
                let Some(bar) = m.bar(name) else { return };
                Ctx::of_bar(bar, &m.face, m.bounds)
            }
            Source::Popup(menu) => Ctx::of_menu(menu, m),
        };
        for p in &lp.popups {
            let (_, items) = c.entries(p);
            let look = PopupLook {
                selected: p.selected,
                by_mouse: p.by_mouse,
                cues: p.cues,
                chevron: p.chevron,
            };
            toolbar::paint_popup(bmp, p.rect, &items, &m.face, p.parent, &look);
        }
    }

    /// The open menus with their entries, the topmost last.
    pub fn open_menus<'m>(&'m self, m: &'m Menus) -> Vec<OpenMenu<'m>> {
        let Some(lp) = &self.lp else { return Vec::new() };
        let c = match &lp.source {
            Source::Bar(name) => match m.bar(name) {
                Some(bar) => Ctx::of_bar(bar, &m.face, m.bounds),
                None => return Vec::new(),
            },
            Source::Popup(menu) => Ctx::of_menu(menu, m),
        };
        let open = lp.popups.iter().map(|p| {
            let (indices, items) = c.entries(p);
            let of = if p.chevron { Some(c.root) } else { c.obj(&p.path) }.unwrap_or_default();
            let rects = toolbar::popup_item_rects(p.rect, &items, &m.face, p.chevron);
            let entries = rects.into_iter().zip(indices).map(|(r, i)| (r, &of[i])).collect();
            OpenMenu { rect: p.rect, entries, selected: p.selected }
        });
        open.collect()
    }

    /// The bar in menu mode, its item whose menu is open and the one selected with the keyboard.
    pub fn active_bar(&self) -> Option<(&str, Option<usize>, Option<usize>)> {
        let lp = self.lp.as_ref()?;
        match &lp.source {
            Source::Bar(name) => Some((name, lp.open, lp.selected)),
            Source::Popup(_) => None,
        }
    }

    /// The open popups' rectangles, the topmost last (for hit tests and repaint areas).
    pub fn popup_rects(&self) -> Vec<Rect> {
        self.lp.as_ref().map(|lp| lp.popups.iter().map(|p| p.rect).collect()).unwrap_or_default()
    }

    /// The selected entry of each open popup (for tests and diagnostics).
    pub fn popup_selection(&self) -> Vec<Option<usize>> {
        self.lp
            .as_ref()
            .map(|lp| lp.popups.iter().map(|p| p.selected).collect())
            .unwrap_or_default()
    }
}
