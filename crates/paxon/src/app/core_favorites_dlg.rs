//! The core switcher, Manage...: the favourites renamed, moved, removed and given a new access
//! (Change access, `core_dlg.rs`) in a copy, written with OK ([`crate::link::Favorites`]); the
//! window stays with the core it works with, also when that one is removed from the list, and
//! takes a new access of it at its next start.

use widgets::Control;
use widgets::input::Event;
use widgets::lists::{Row, select_row, selected_row};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow, FormId};

use crate::Forms;
use crate::forms::core_favorites::id;
use crate::link::{CoreChoice, Favorite, Favorites};

use super::App;
use super::dialogs::Dialog;
use super::ui;

/// The open dialog: the favourites as they are being changed.
struct FavoritesDialog {
    favorites: Favorites,
    /// The accesses changed: each favourite's choice before and after.
    changed: Vec<(CoreChoice, CoreChoice)>,
}

/// How a favourite is reached, as the list shows it.
fn reached(f: &Favorite) -> String {
    match (f.address.trim(), f.relay.trim()) {
        (a, "") => paxon_core::transport::shown(a),
        ("", r) => r.to_string(),
        (a, r) => format!("{}, {r}", paxon_core::transport::shown(a)),
    }
}

impl FavoritesDialog {
    fn selected(root: &Control) -> Option<usize> {
        root.find_list(id::FAVORITES).and_then(selected_row)
    }

    /// The list from the favourites, row `select` selected.
    fn fill(&self, root: &mut Control, select: Option<usize>) {
        if let Some(lv) = root.find_list_mut(id::FAVORITES) {
            lv.rows = self
                .favorites
                .cores
                .iter()
                .map(|f| Row::new([f.label.clone(), reached(f)]))
                .collect();
            select_row(lv, select);
        }
        let name = select.and_then(|i| self.favorites.cores.get(i)).map(|f| f.label.clone());
        ui::set_text(root, id::NAME, &name.unwrap_or_default());
        self.update(root);
    }

    /// The buttons and the name only for a favourite selected (OK only with every name given).
    fn update(&self, root: &mut Control) {
        let selected = Self::selected(root);
        let last = self.favorites.cores.len().saturating_sub(1);
        ui::set_enabled(root, id::UP, selected.is_some_and(|i| i > 0));
        ui::set_enabled(root, id::DOWN, selected.is_some_and(|i| i < last));
        ui::set_enabled(root, id::REMOVE, selected.is_some());
        ui::set_enabled(root, id::CHANGE_ACCESS, selected.is_some());
        ui::set_enabled(root, id::NAME_LABEL, selected.is_some());
        ui::set_enabled(root, id::NAME, selected.is_some());
        let named = self.favorites.cores.iter().all(|f| !f.label.trim().is_empty());
        ui::set_enabled(root, id::OK, named);
    }
}

impl Dialog for FavoritesDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let root = cx.root();
        let selected = Self::selected(root);
        match event {
            Event::Click(n) if n == id::CHANGE_ACCESS => {
                if let Some(i) = selected
                    && let Some(f) = self.favorites.cores.get(i).cloned()
                {
                    let manage = cx.form();
                    app.open_change_access(forms, cx, manage, &f, i);
                }
                return Flow::Continue;
            }
            Event::Change(n) if n == id::FAVORITES => {
                let name = selected.and_then(|i| self.favorites.cores.get(i));
                let name = name.map(|f| f.label.clone()).unwrap_or_default();
                ui::set_text(root, id::NAME, &name);
            }
            Event::Change(n) if n == id::NAME => {
                if let Some(i) = selected
                    && let Some(f) = self.favorites.cores.get_mut(i)
                {
                    f.label = ui::text(root, id::NAME).trim().to_string();
                    if let Some(lv) = root.find_list_mut(id::FAVORITES)
                        && let Some(row) = lv.rows.get_mut(i)
                    {
                        *row = Row::new([f.label.clone(), reached(f)]);
                        row.selected = true;
                    }
                }
            }
            Event::Click(n) if n == id::UP || n == id::DOWN => {
                if let Some(i) = selected {
                    let j = if n == id::UP { i.checked_sub(1) } else { Some(i + 1) };
                    if let Some(j) = j.filter(|&j| j < self.favorites.cores.len()) {
                        self.favorites.cores.swap(i, j);
                        self.fill(root, Some(j));
                    }
                }
            }
            Event::Click(n) if n == id::REMOVE => {
                if let Some(i) = selected.filter(|&i| i < self.favorites.cores.len()) {
                    self.favorites.cores.remove(i);
                    let next = i.min(self.favorites.cores.len().saturating_sub(1));
                    self.fill(root, (!self.favorites.cores.is_empty()).then_some(next));
                }
            }
            _ => {}
        }
        if matches!(event, Event::Change(_) | Event::Click(_)) {
            self.update(cx.root());
        }
        Flow::Continue
    }

    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        result: DialogResult,
        _: &mut Control,
    ) {
        if result != DialogResult::Ok {
            return;
        }
        app.keep_favorites(cx, &self.favorites);
        // the core the window works with: its new access from the next start on
        let Some(settings) = app.config_path.as_deref() else { return };
        let mut saved = CoreChoice::load(settings);
        let before = saved.clone();
        for (old, new) in &self.changed {
            if saved.remote && Favorite::of(old, "").is(&saved) {
                saved = new.clone();
            }
        }
        if saved != before
            && let Err(e) = saved.save(settings)
        {
            crate::log::error(format_args!("{}: {e}", settings.display()));
        }
    }
}

impl App {
    /// The core switcher, Manage.
    pub(super) fn open_core_favorites(&mut self, forms: &Forms, cx: &mut Context) {
        if self.config_path.is_none() {
            return;
        }
        let mut d = match forms.live_form(id::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => return crate::log::error(format_args!("{}: {e}", id::FORM)),
        };
        let dialog = FavoritesDialog { favorites: self.favorites(), changed: Vec::new() };
        let first = (!dialog.favorites.cores.is_empty()).then_some(0);
        dialog.fill(&mut d, first);
        self.dialogs.show_modal(cx, d, dialog);
    }

    /// Change access gave favourite `index` of Manage (form `manage`) the access of `new`
    /// (its short name too): in Manage's copy.
    pub(super) fn change_favorite_access(
        &mut self,
        cx: &mut Context,
        manage: FormId,
        index: usize,
        new: Favorite,
    ) {
        let Some(d) = self.dialogs.get_mut::<FavoritesDialog>(manage) else { return };
        let Some(f) = d.favorites.cores.get_mut(index) else { return };
        d.changed.push((f.choice(), new.choice()));
        *f = new;
        if let Some(root) = cx.get(manage) {
            d.fill(root, Some(index));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_favorite_is_shown_by_how_it_is_reached() {
        let f = |address: &str, relay: &str| Favorite {
            address: address.into(),
            relay: relay.into(),
            ..Favorite::default()
        };
        assert_eq!(reached(&f("pi:7040", "")), "pi:7040");
        assert_eq!(reached(&f("", "wss://relay.paxon.app")), "wss://relay.paxon.app");
        assert_eq!(reached(&f("pi:7040", "wss://r")), "pi:7040, wss://r");
    }
}
