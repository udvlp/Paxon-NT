//! Bars, menu items and actions of a form.

use super::{ActionState, Control};
use crate::bitmap::Rect;
use crate::font::Fonts;
use crate::widget::{self, Kind};

impl Control {
    /// The toolbars of a dock.
    pub fn bars(&self) -> &[widget::Toolbar] {
        match &self.kind {
            Kind::Dock(bars) => bars,
            _ => &[],
        }
    }

    pub fn bars_mut(&mut self) -> &mut [widget::Toolbar] {
        match &mut self.kind {
            Kind::Dock(bars) => bars,
            _ => &mut [],
        }
    }

    /// The toolbar `name` of a dock in this control or below.
    pub fn bar_mut(&mut self, name: &str) -> Option<&mut widget::Toolbar> {
        if let Kind::Dock(bars) = &mut self.kind
            && let Some(i) = bars.iter().position(|b| b.name == name)
        {
            return bars.get_mut(i);
        }
        self.children.iter_mut().find_map(|c| c.bar_mut(name))
    }

    /// The toolbar `name` of a dock in this control or below.
    pub fn bar(&self, name: &str) -> Option<&widget::Toolbar> {
        self.bars()
            .iter()
            .find(|b| b.name == name)
            .or_else(|| self.children.iter().find_map(|c| c.bar(name)))
    }

    /// Runs `f` on every menu and toolbar item of this control and below (bars, their
    /// submenus, context menus).
    pub fn for_each_item_mut(&mut self, f: &mut impl FnMut(&mut widget::MenuItem)) {
        fn walk(items: &mut [widget::MenuItem], f: &mut impl FnMut(&mut widget::MenuItem)) {
            for i in items {
                f(i);
                if let Some(sub) = i.submenu.as_mut() {
                    walk(sub, f);
                }
            }
        }
        for bar in self.bars_mut() {
            walk(&mut bar.items, f);
        }
        for m in &mut self.menus {
            walk(&mut m.items, f);
        }
        for c in &mut self.children {
            c.for_each_item_mut(f);
        }
    }

    /// The menu or toolbar item `name` in this control or below.
    pub fn find_item(&self, name: &str) -> Option<&widget::MenuItem> {
        self.find_item_by(&|i| i.name == name)
    }

    /// The first menu or toolbar item named `name` or running the action `name`.
    pub fn item_of_action(&self, name: &str) -> Option<&widget::MenuItem> {
        self.find_item_by(&|i| i.name == name || i.action.as_deref().is_some_and(|a| a == name))
    }

    /// The first menu or toolbar item in this control or below for which `f` holds.
    pub fn find_item_by(
        &self,
        f: &impl Fn(&widget::MenuItem) -> bool,
    ) -> Option<&widget::MenuItem> {
        fn find<'a>(
            items: &'a [widget::MenuItem],
            f: &impl Fn(&widget::MenuItem) -> bool,
        ) -> Option<&'a widget::MenuItem> {
            items.iter().find_map(|i| {
                if f(i) {
                    return Some(i);
                }
                find(i.submenu.as_deref()?, f)
            })
        }
        self.bars()
            .iter()
            .find_map(|b| find(&b.items, f))
            .or_else(|| self.menus.iter().find_map(|m| find(&m.items, f)))
            .or_else(|| self.children.iter().find_map(|c| c.find_item_by(f)))
    }

    /// The action `name` of the window.
    pub fn action(&self, name: &str) -> Option<&widget::Action> {
        self.window()?.actions.iter().find(|a| a.name == name)
    }

    /// Changes the action `name` and the menu and toolbar items that run it or are named so.
    pub fn update_action(&mut self, name: &str, f: impl Fn(&mut ActionState)) {
        if let Some(a) =
            self.window_mut().and_then(|w| w.actions.iter_mut().find(|a| a.name == name))
        {
            let mut s = ActionState {
                enabled: a.enabled,
                checked: a.checked,
                visible: true,
                image_index: a.image_index,
            };
            f(&mut s);
            (a.enabled, a.checked, a.image_index) = (s.enabled, s.checked, s.image_index);
        }
        self.for_each_item_mut(&mut |i| {
            if i.name == name || i.action.as_deref().is_some_and(|a| a == name) {
                let mut s = ActionState {
                    enabled: i.enabled,
                    checked: i.checked,
                    visible: i.visible,
                    image_index: i.image_index,
                };
                f(&mut s);
                (i.enabled, i.checked, i.visible, i.image_index) =
                    (s.enabled, s.checked, s.visible, s.image_index);
            }
        });
    }

    /// Opens the submenu `name` of a toolbar (as if clicked); false if there is none.
    pub fn open_menu(&mut self, name: &str) -> bool {
        for bar in self.bars_mut() {
            if bar.items.iter().any(|i| i.name == name) {
                bar.open_menu = Some(name.to_string());
                return true;
            }
        }
        self.children.iter_mut().any(|c| c.open_menu(name))
    }

    /// Where the toolbar item `name` is, in coordinates of this control.
    pub fn toolbar_item_rect(&self, fonts: &Fonts, name: &str) -> Option<Rect> {
        if matches!(self.kind, Kind::Dock(_)) {
            let face = fonts.dialog(false);
            for (r, bar, items, _) in self.dock_bars(&face, &fonts.assets()) {
                let visible: Vec<_> = bar.items.iter().filter(|c| c.visible).collect();
                if let Some(i) = visible.iter().position(|c| c.name == name) {
                    return crate::toolbar::item_rects(r, &items, &face, bar.shrink)
                        .get(i)
                        .copied();
                }
            }
        }
        self.children.iter().filter(|c| c.visible).find_map(|c| {
            let r = c.toolbar_item_rect(fonts, name)?;
            Some(if c.is_window() { r } else { r.offset(c.rect.x, c.rect.y) })
        })
    }
}
