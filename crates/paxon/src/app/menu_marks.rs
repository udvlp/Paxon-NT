//! The marks at the right end of the main window's menu bar: a new version of Paxon or for
//! the core (its number; a click installs it), the radio ports (all ready or
//! not; a click opens the settings on the devices' page) and the core switcher (the core on this computer
//! or another with its name, connected, connecting again or being switched; its list in
//! `core_switcher.rs`).

use crate::forms::main::id as main_win;
use paxcore::{DeviceStatus, LinkState};
use widgets::Control;
use widgets::status_mark::{Symbol, Tone};
use widgets::widget::MenuItem;

use super::PortState;

/// Runs `f` on the menu bar's item `name`.
fn with_item(root: &mut Control, name: &str, f: impl FnOnce(&mut MenuItem)) {
    let mut f = Some(f);
    root.for_each_item_mut(&mut |i| {
        if i.name == name
            && let Some(f) = f.take()
        {
            f(i);
        }
    });
}

/// The core the window works with; none before it has one.
pub(super) fn show_core(root: &mut Control, link: Option<&LinkState>) {
    use i18n::main as t;
    with_item(root, main_win::CORE_MENU, |item| {
        let Some(l) = link else {
            // (in a page the way to one)
            item.visible = cfg!(target_family = "wasm");
            item.hint = t::CORE_NOT_CONNECTED.text().to_string();
            if let Some(m) = &mut item.mark {
                (m.symbol, m.tone) = (Symbol::Globe, Tone::Bad);
            }
            return;
        };
        item.visible = true;
        let (tone, hint) = match l {
            l if l.refused => (Tone::Bad, i18n::tr!(t::CORE_PANE_REFUSED_HINT, &l.address)),
            l if !l.connected => (Tone::Bad, i18n::tr!(t::CORE_PANE_LOST_HINT, &l.address)),
            l if l.local => (Tone::Good, t::CORE_LOCAL_HINT.text().to_string()),
            l => (Tone::Good, i18n::tr!(t::CORE_PANE_HINT, &l.address)),
        };
        item.hint = hint;
        if let Some(m) = &mut item.mark {
            m.symbol = if l.local { Symbol::Computer } else { Symbol::Globe };
            m.tone = tone;
        }
    });
}

/// The name of the core the window works with, right of its symbol (`label`: a menu caption,
/// its `&` doubled).
pub(super) fn show_core_label(root: &mut Control, label: &str) {
    with_item(root, main_win::CORE_MENU, |item| {
        if item.caption != label {
            item.caption = label.to_string();
        }
    });
}

/// The window is switching to another core (the core switcher).
pub(super) fn show_core_switching(root: &mut Control) {
    with_item(root, main_win::CORE_MENU, |item| {
        item.visible = true;
        item.hint = i18n::main::CORE_PANE_SWITCHING.text().to_string();
        if let Some(m) = &mut item.mark {
            m.tone = Tone::Busy;
        }
    });
}

/// The ports of the devices: whether one is not ready, each with its state; without ports the
/// symbol has no dot.
pub(super) fn show_ports<'a>(root: &mut Control, states: impl Iterator<Item = &'a PortState>) {
    use i18n::main as t;
    let states: Vec<&PortState> = states.collect();
    let ready = states.iter().all(|s| s.status == DeviceStatus::Ready);
    // the short hint before "|", then a line for each port
    let (head, tone) = match ready {
        _ if states.is_empty() => (t::HINT_NO_DEVICES, Tone::None),
        true => (t::HINT_READY, Tone::Good),
        false => (t::HINT_NOT_READY, Tone::Bad),
    };
    let mut hint = head.text().split('|').next().unwrap_or_default().to_string();
    for s in &states {
        hint.push('\r');
        match &s.info {
            Some(i) => hint.push_str(&format!("{}: {}", i.name, s.text())),
            None => hint.push_str(&s.text()),
        }
    }
    with_item(root, main_win::PORTS_ITEM, |item| {
        item.hint = hint;
        if let Some(m) = &mut item.mark {
            m.tone = tone;
        }
    });
}

/// The beacons that repeat: what they do and whether all go out; None: none. Their menu item
/// is checked, not the mark (a checked item of the bar has a frame).
pub(super) fn show_beacon(root: &mut Control, running: Option<(String, bool)>) {
    with_item(root, main_win::BEACON_ITEM, |item| item.checked = running.is_some());
    with_item(root, main_win::BEACON_MARK, |item| {
        item.visible = running.is_some();
        let Some((hint, good)) = running else { return };
        item.hint = hint;
        if let Some(m) = &mut item.mark {
            m.tone = if good { Tone::Good } else { Tone::Bad };
        }
    });
}

/// The version a click installs, what it does and whether it can be clicked; None: none.
pub(super) fn show_update(root: &mut Control, update: Option<(String, String, bool)>) {
    with_item(root, main_win::UPDATE_BUTTON, |item| {
        item.visible = update.is_some();
        (item.caption, item.hint, item.enabled) = update.unwrap_or_default();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use widgets::font::Fonts;
    use widgets::status_mark::StatusMark;

    fn core(root: &Control) -> (bool, StatusMark, String) {
        let item = root.find_item(main_win::CORE_MENU).unwrap();
        (item.visible, item.mark.unwrap(), item.hint.clone())
    }

    /// The core's mark: a computer for a core on this computer, a globe for one on another,
    /// green while connected, red while connecting again, amber while switching; a list to
    /// open, at the right end of the menu bar.
    #[test]
    fn the_menu_bar_shows_the_core() {
        let fonts = Fonts::new(None, &[]);
        let mut root = crate::forms::main::build(i18n::Language::German, &fonts);
        let item = root.find_item(main_win::CORE_MENU).unwrap();
        assert!(item.right && item.submenu.is_some());
        assert!(!core(&root).0);
        let mut s = LinkState {
            address: "127.0.0.1:9453".into(),
            local: true,
            connected: true,
            generation: 0,
            program: String::new(),
            refused: false,
        };
        show_core(&mut root, Some(&s));
        let (visible, m, _) = core(&root);
        assert!(visible && m.drop_down);
        assert_eq!((m.symbol, m.tone), (Symbol::Computer, Tone::Good));
        s = LinkState { address: "pi:9453".into(), local: false, ..s };
        show_core(&mut root, Some(&s));
        let (_, m, hint) = core(&root);
        assert_eq!((m.symbol, m.tone), (Symbol::Globe, Tone::Good));
        assert!(hint.contains("pi:9453"), "{hint}");
        s.connected = false;
        show_core(&mut root, Some(&s));
        assert_eq!(core(&root).1.tone, Tone::Bad);
        s.refused = true;
        show_core(&mut root, Some(&s));
        let (_, m, hint) = core(&root);
        assert_eq!(m.tone, Tone::Bad);
        assert!(hint.contains("Schlüssel") && hint.contains("pi:9453"), "{hint}");
        show_core_switching(&mut root);
        assert_eq!(core(&root).1.tone, Tone::Busy);
        show_core(&mut root, None);
        assert!(!core(&root).0);
    }
}
