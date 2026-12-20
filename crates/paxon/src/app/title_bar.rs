//! The status symbols of the main window's own title bar: the core switcher (the core on this
//! computer or another with its name, connected, connecting again or being switched; a click
//! opens its list, `core_switcher.rs`) and the radio ports (all ready or not; a click opens
//! View › Device status). They are kept up to date while the bar is hidden as well.

use crate::forms::main::id as main_win;
use paxcore::{DeviceStatus, LinkState};
use widgets::Control;
use widgets::titlebar::{StatusIcon, Symbol, Tone};
use widgets::widget::Kind;

use super::PortState;

/// The symbol `name` of the main window's title bar.
fn icon<'a>(root: &'a mut Control, name: &str) -> Option<&'a mut StatusIcon> {
    let Kind::TitleBar(bar) = &mut root.find_mut(main_win::TITLE_BAR)?.kind else { return None };
    bar.icons.iter_mut().find(|i| i.name == name)
}

/// The core the window works with; none before it has one.
pub(super) fn show_core(root: &mut Control, link: Option<&LinkState>) {
    use i18n::main as t;
    let Some(icon) = icon(root, main_win::TITLE_CORE) else { return };
    let Some(l) = link else {
        icon.visible = false;
        return;
    };
    icon.visible = true;
    icon.symbol = if l.local { Symbol::Computer } else { Symbol::Globe };
    (icon.tone, icon.hint) = match l {
        l if l.refused => (Tone::Bad, i18n::tr!(t::CORE_PANE_REFUSED_HINT, &l.address)),
        l if !l.connected => (Tone::Bad, i18n::tr!(t::CORE_PANE_LOST_HINT, &l.address)),
        l if l.local => (Tone::Good, t::CORE_LOCAL_HINT.text().to_string()),
        l => (Tone::Good, i18n::tr!(t::CORE_PANE_HINT, &l.address)),
    };
}

/// The name of the core the window works with, right of its symbol (the core switcher).
pub(super) fn show_core_label(root: &mut Control, label: &str, face: &widgets::font::Face) {
    if let Some(icon) = icon(root, main_win::TITLE_CORE)
        && icon.label != label
    {
        icon.set_label(label, face);
    }
}

/// Where the core's symbol is in the main window `root`: the core switcher's list opens below
/// it. None without a title bar of its own.
pub(super) fn core_rect(root: &Control) -> Option<widgets::bitmap::Rect> {
    root.title_bar()?;
    let c = root.find(main_win::TITLE_BAR)?;
    let Kind::TitleBar(bar) = &c.kind else { return None };
    let i = bar.icons.iter().position(|i| i.name == main_win::TITLE_CORE)?;
    let (_, r) = bar.icon_rects(c.rect.w).into_iter().find(|(j, _)| *j == i)?;
    Some(r.offset(c.rect.x, c.rect.y))
}

/// The device picture of the status bar only where the window has no title bar of its own
/// (Windows 7, 8): else the ports' symbol there shows the devices' state.
pub(super) fn show_device_pane(root: &mut Control) {
    let own = root.title_bar().is_some();
    if let Some(Kind::StatusBar(panes)) = root.find_mut(main_win::STATUS_BAR).map(|b| &mut b.kind)
        && let Some(p) =
            panes.iter_mut().find(|p| p.control.as_deref() == Some(main_win::DEVICE_IMAGE))
    {
        p.size = if own { 0 } else { DEVICE_PANE };
    }
    if let Some(c) = root.find_mut(main_win::DEVICE_IMAGE) {
        c.visible = !own;
    }
}

/// The width of the status bar's device pane.
const DEVICE_PANE: i32 = 19;

/// The window is switching to another core (the core switcher).
pub(super) fn show_core_switching(root: &mut Control) {
    if let Some(icon) = icon(root, main_win::TITLE_CORE) {
        icon.visible = true;
        icon.tone = Tone::Busy;
        icon.hint = i18n::main::CORE_PANE_SWITCHING.text().to_string();
    }
}

/// The ports of the devices: whether one is not ready, each with its state; none without
/// ports.
pub(super) fn show_ports<'a>(root: &mut Control, states: impl Iterator<Item = &'a PortState>) {
    use i18n::main as t;
    let Some(icon) = icon(root, main_win::TITLE_PORTS) else { return };
    let states: Vec<&PortState> = states.collect();
    icon.visible = !states.is_empty();
    let ready = states.iter().all(|s| s.status == DeviceStatus::Ready);
    icon.tone = if ready { Tone::Good } else { Tone::Bad };
    // the short hint before "|", then a line for each port
    let head = if ready { t::HINT_READY } else { t::HINT_NOT_READY };
    let mut hint = head.text().split('|').next().unwrap_or_default().to_string();
    for s in &states {
        hint.push('\r');
        match &s.info {
            Some(i) => hint.push_str(&format!("{}: {}", i.name, s.text())),
            None => hint.push_str(&s.text()),
        }
    }
    icon.hint = hint;
}

#[cfg(test)]
mod tests {
    use super::*;
    use widgets::font::Fonts;
    use widgets::titlebar::TitleBar;

    fn bar(root: &Control) -> &TitleBar {
        let Some(Kind::TitleBar(t)) = root.find(main_win::TITLE_BAR).map(|c| &c.kind) else {
            panic!("no title bar")
        };
        t
    }

    /// The core's symbol: a computer for a core on this computer, a globe for one on another,
    /// green while connected, red while connecting again, amber while switching.
    #[test]
    fn the_title_bar_shows_the_core() {
        let fonts = Fonts::new(None, &[]);
        let mut root = crate::forms::main::build(i18n::Language::German, &fonts);
        let core = |root: &Control| bar(root).icons[0].clone();
        assert!(!core(&root).visible);
        let mut s = LinkState {
            address: "127.0.0.1:9453".into(),
            local: true,
            connected: true,
            generation: 0,
            program: String::new(),
            refused: false,
        };
        show_core(&mut root, Some(&s));
        let c = core(&root);
        assert!(c.visible);
        assert_eq!((c.symbol, c.tone), (Symbol::Computer, Tone::Good));
        assert_eq!(c.action, main_win::CORE_SWITCHER);
        assert!(c.drop_down);
        s = LinkState { address: "pi:9453".into(), local: false, ..s };
        show_core(&mut root, Some(&s));
        let c = core(&root);
        assert_eq!((c.symbol, c.tone), (Symbol::Globe, Tone::Good));
        assert!(c.hint.contains("pi:9453"), "{}", c.hint);
        s.connected = false;
        show_core(&mut root, Some(&s));
        assert_eq!(core(&root).tone, Tone::Bad);
        s.refused = true;
        show_core(&mut root, Some(&s));
        let c = core(&root);
        assert_eq!(c.tone, Tone::Bad);
        assert!(c.hint.contains("Schlüssel") && c.hint.contains("pi:9453"), "{}", c.hint);
        show_core_switching(&mut root);
        assert_eq!(core(&root).tone, Tone::Busy);
        show_core(&mut root, None);
        assert!(!core(&root).visible);
    }
}
