//! File › Core connection: the core the window runs on from the next start, this computer's
//! or one on another computer ([`paxon::link::CoreChoice`], next to the settings).

use widgets::Control;
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use i18n::form::core_connection as t;
use paxon::forms::core_connection::id;
use paxon::link::CoreChoice;

use super::App;
use super::dialogs::Dialog;
use super::ui;
use crate::Forms;

/// The open dialog.
struct CoreDialog;

/// What is wrong with the core on another computer as typed; None: nothing (or the local core
/// is chosen).
fn problem(choice: &CoreChoice) -> Option<i18n::Id> {
    if !choice.remote {
        return None;
    }
    let address = choice.address.trim();
    let valid = address
        .rsplit_once(':')
        .is_some_and(|(host, port)| !host.is_empty() && port.parse::<u16>().is_ok_and(|p| p > 0));
    if !valid {
        Some(t::BAD_ADDRESS)
    } else if choice.name.trim().is_empty() {
        Some(t::NO_NAME)
    } else if choice.key().is_none() {
        Some(t::BAD_KEY)
    } else {
        None
    }
}

/// The choice as the dialog `root` shows it.
fn read(root: &Control) -> CoreChoice {
    CoreChoice {
        remote: ui::checked(root, id::REMOTE),
        address: ui::text(root, id::ADDRESS).trim().to_string(),
        name: ui::text(root, id::NAME).trim().to_string(),
        key: ui::text(root, id::KEY).trim().to_string(),
    }
}

/// The fields of the other computer only for it; OK only for a choice without problem, whose
/// problem shows in place of the note.
fn update(root: &mut Control) {
    let choice = read(root);
    for f in [id::ADDRESS_LABEL, id::ADDRESS, id::NAME_LABEL, id::NAME, id::KEY_LABEL, id::KEY] {
        ui::set_enabled(root, f, choice.remote);
    }
    let problem = problem(&choice);
    ui::set_caption(root, id::NOTE, problem.unwrap_or(t::NOTE).text());
    ui::set_enabled(root, id::OK, problem.is_none());
}

impl Dialog for CoreDialog {
    fn event(&mut self, _: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        if matches!(event, Event::Change(_) | Event::Click(_)) {
            update(cx.root());
        }
        Flow::Continue
    }

    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        let Some(settings) = app.config_path.as_deref() else { return };
        let choice = read(root);
        if result != DialogResult::Ok || problem(&choice).is_some() {
            return;
        }
        // the other computer's data kept while the local core is chosen
        let choice = if choice.remote {
            choice
        } else {
            CoreChoice { remote: false, ..CoreChoice::load(settings) }
        };
        if let Err(e) = choice.save(settings) {
            paxon::log::error(format_args!("{}: {e}", CoreChoice::path(settings).display()));
        }
    }
}

impl App {
    /// File › Core connection.
    pub(super) fn open_core_connection(&mut self, forms: &Forms, cx: &mut Context) {
        let Some(settings) = self.config_path.as_deref() else { return };
        let mut d = match forms.live_form(id::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => return paxon::log::error(format_args!("{}: {e}", id::FORM)),
        };
        let choice = CoreChoice::load(settings);
        ui::set_checked(&mut d, if choice.remote { id::REMOTE } else { id::LOCAL }, true);
        ui::set_text(&mut d, id::ADDRESS, &choice.address);
        ui::set_text(&mut d, id::NAME, &choice.name);
        ui::set_text(&mut d, id::KEY, &choice.key);
        update(&mut d);
        self.dialogs.show_modal(cx, d, CoreDialog);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_core_elsewhere_needs_address_name_and_key() {
        let key = "03".repeat(32);
        let ok =
            CoreChoice { remote: true, address: "pi:40259".into(), name: "laptop".into(), key };
        assert_eq!(problem(&ok), None);
        assert_eq!(problem(&CoreChoice::default()), None);
        let bad = |c: CoreChoice| problem(&c);
        assert_eq!(bad(CoreChoice { address: "pi".into(), ..ok.clone() }), Some(t::BAD_ADDRESS));
        assert_eq!(bad(CoreChoice { address: ":1".into(), ..ok.clone() }), Some(t::BAD_ADDRESS));
        assert_eq!(bad(CoreChoice { address: "pi:0".into(), ..ok.clone() }), Some(t::BAD_ADDRESS));
        assert_eq!(bad(CoreChoice { address: "[::1]:5".into(), ..ok.clone() }), None);
        assert_eq!(bad(CoreChoice { name: " ".into(), ..ok.clone() }), Some(t::NO_NAME));
        assert_eq!(bad(CoreChoice { key: "12ab".into(), ..ok.clone() }), Some(t::BAD_KEY));
        // the local core needs none of it
        assert_eq!(bad(CoreChoice { remote: false, address: "x".into(), ..ok }), None);
    }
}
