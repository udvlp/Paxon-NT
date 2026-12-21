//! The core switcher: the core the window works with, named right of its symbol at the right
//! end of the menu bar; a click opens its list. First the core of this computer (named as the
//! computer), then the cores on other computers in the order the user keeps them
//! ([`Favorites`]), the active one checked; a click on another goes over to it
//! (`core_switch.rs`). Below: the update of a core older than the window, Add another
//! computer, Reachable from other computers (the core of this computer only) and Manage.
//! Ahead of all, greyed, and as the hint of the switcher: how the core runs
//! (`core_state.rs`).

use widgets::Control;
use widgets::widget::MenuItem;
use widgets::window::Context;

use crate::forms::main::id as main_win;
use crate::link::{CoreChoice, Favorites, computer_name, default_label};

use super::App;

/// The longest name shown in the menu bar; a longer one is cut with "…".
const LABEL_MAX: usize = 24;

/// Which core of the list the window works with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Active {
    /// The core of this computer (also before there is one).
    Local,
    /// A favourite, by its index.
    Favorite(usize),
    /// A core on another computer that is not among them (removed meanwhile).
    Other,
}

/// `name` for a menu caption: an `&` is shown, not taken as an access key.
fn plain(name: &str) -> String {
    name.replace('&', "&&")
}

/// `name` cut to [`LABEL_MAX`] characters.
pub(super) fn short(name: &str) -> String {
    if name.chars().count() <= LABEL_MAX {
        return name.to_string();
    }
    let mut s: String = name.chars().take(LABEL_MAX - 1).collect();
    s.push('…');
    s
}

/// The name of this computer's core: the computer's.
fn local_name() -> String {
    let name = computer_name();
    if name.is_empty() { i18n::main::CORE_THIS_COMPUTER.text().to_string() } else { name }
}

/// The head of the list: the lines of the overview of the core, greyed, and a separator.
fn state_items(overview: &[String]) -> Vec<MenuItem> {
    let mut items: Vec<MenuItem> = overview
        .iter()
        .enumerate()
        .map(|(i, line)| MenuItem {
            name: format!("{}{i}", main_win::CORE_STATE_ITEM),
            caption: plain(line),
            enabled: false,
            ..Default::default()
        })
        .collect();
    items.push(MenuItem {
        name: format!("{}separator", main_win::CORE_STATE_ITEM),
        separator: true,
        ..Default::default()
    });
    items
}

/// The items of the list ahead of the fixed ones: this computer, then the favourites.
fn core_items(favorites: &Favorites, active: Active) -> Vec<MenuItem> {
    let mut items = vec![MenuItem {
        name: main_win::CORE_LOCAL_ITEM.into(),
        caption: plain(&local_name()),
        checked: active == Active::Local,
        ..Default::default()
    }];
    for (i, f) in favorites.cores.iter().enumerate() {
        items.push(MenuItem {
            name: format!("{}{i}", main_win::FAVORITE_ITEM),
            caption: plain(&f.label),
            checked: active == Active::Favorite(i),
            ..Default::default()
        });
    }
    items
}

impl App {
    /// The favourites as kept next to the settings.
    pub(super) fn favorites(&self) -> Favorites {
        self.config_path.as_deref().map(Favorites::load).unwrap_or_default()
    }

    /// Which core of `favorites` the window works with, and its name.
    fn active_core(&self, favorites: &Favorites) -> (Active, String) {
        let remote = self.core.link_state().is_some_and(|l| !l.local);
        let Some(settings) = self.config_path.as_deref().filter(|_| remote) else {
            return (Active::Local, local_name());
        };
        let choice = CoreChoice::load(settings);
        match favorites.position(&choice) {
            Some(i) => (Active::Favorite(i), favorites.cores[i].label.clone()),
            None => (Active::Other, default_label(&choice, "")),
        }
    }

    /// The name of the core on another computer the window works with; None for this
    /// computer's.
    pub(super) fn remote_core_name(&self) -> Option<String> {
        match self.active_core(&self.favorites()) {
            (Active::Local, _) => None,
            (_, name) => Some(short(&name)),
        }
    }

    /// Writes the favourites and shows them in the switcher; a failure is logged.
    pub(super) fn keep_favorites(&mut self, cx: &mut Context, favorites: &Favorites) {
        let Some(settings) = self.config_path.as_deref() else { return };
        if let Err(e) = favorites.save(settings) {
            crate::log::error(format_args!("{}: {e}", Favorites::path(settings).display()));
        }
        if let Some(main) = cx.find(main_win::FORM)
            && let Some(root) = cx.get(main)
        {
            self.show_core_switcher(root);
        }
    }

    /// The switcher as things are: the name in the menu bar, the list, and the items that name
    /// the core.
    pub(super) fn show_core_switcher(&self, root: &mut Control) {
        use i18n::form::main as t;
        let favorites = self.favorites();
        let (active, name) = self.active_core(&favorites);
        super::menu_marks::show_core_label(root, &plain(&short(&name)));
        let link = self.link.as_ref();
        let overview = super::core_state::lines(
            &name,
            link.map_or("", |l| l.program.as_str()),
            link.is_some_and(|l| l.connected),
            self.ui.core_state.state.as_ref(),
            std::time::Instant::now(),
        );
        root.for_each_item_mut(&mut |i| {
            if i.name == main_win::CORE_MENU {
                let sub = i.submenu.get_or_insert_with(Vec::new);
                sub.retain(|i| {
                    i.name != main_win::CORE_LOCAL_ITEM
                        && !i.name.starts_with(main_win::FAVORITE_ITEM)
                        && !i.name.starts_with(main_win::CORE_STATE_ITEM)
                });
                let mut items = state_items(&overview);
                items.extend(core_items(&favorites, active));
                sub.splice(0..0, items);
                i.hint = overview.join(" · ");
            }
        });
        let local = active == Active::Local;
        let named = plain(&short(&name));
        let update = root.action(main_win::CORE_UPDATE).is_some_and(|a| a.enabled);
        root.for_each_item_mut(&mut |i| match i.name.as_str() {
            main_win::REMOTE_ACCESS_ITEM => i.visible = local,
            main_win::CORE_UPDATE_ITEM => {
                i.visible = update;
                i.caption = i18n::tr!(t::CORE_UPDATE, &named);
            }
            main_win::CORE_FILES_ITEM => {
                i.visible = !local;
                i.caption = i18n::tr!(t::CORE_FILES, &named);
            }
            _ => {}
        });
    }

    /// A core chosen in the switcher's list (`item`): the window goes over to it. False for
    /// any other item.
    pub(super) fn core_switcher_click(&mut self, cx: &mut Context, item: &str) -> bool {
        let Some(settings) = self.config_path.clone() else { return false };
        let choice = if item == main_win::CORE_LOCAL_ITEM {
            // the other computer's data kept while the local core runs
            CoreChoice { remote: false, ..CoreChoice::load(&settings) }
        } else if let Some(i) = item.strip_prefix(main_win::FAVORITE_ITEM) {
            let Some(f) =
                i.parse::<usize>().ok().and_then(|i| self.favorites().cores.get(i).cloned())
            else {
                return true;
            };
            f.choice()
        } else {
            return false;
        };
        self.choose_core(cx, choice);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_is_cut() {
        assert_eq!(short("oscar"), "oscar");
        let long = "a".repeat(30);
        assert_eq!(short(&long).chars().count(), LABEL_MAX);
        assert!(short(&long).ends_with('…'));
        assert_eq!(plain("R&D"), "R&&D");
    }
}
