//! File › Core connection: the core the window runs on from the next start, this computer's
//! or one on another computer ([`paxon::link::CoreChoice`], next to the settings), reached at
//! its address or through its relay; an access line pasted in fills in the fields.

use widgets::Control;
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use i18n::form::core_connection as t;
use paxon::forms::core_connection::id;
use paxon::link::CoreChoice;
use paxon_core::access::Access;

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
    let relay = choice.relay.trim();
    let valid = proto::with_port(address)
        .rsplit_once(':')
        .is_some_and(|(host, port)| !host.is_empty() && port.parse::<u16>().is_ok_and(|p| p > 0));
    if !valid && !(address.is_empty() && !relay.is_empty()) {
        Some(t::BAD_ADDRESS)
    } else if !relay.is_empty() && paxon_core::relay::parse_url(relay).is_err() {
        Some(t::BAD_RELAY)
    } else if !relay.is_empty() && choice.relay().is_none() {
        Some(t::BAD_CORE)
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
        relay: ui::text(root, id::RELAY).trim().to_string(),
        core: ui::text(root, id::CORE).trim().to_string(),
    }
}

/// Shows `choice` in the fields.
fn show(root: &mut Control, choice: &CoreChoice) {
    ui::set_text(root, id::ADDRESS, &choice.address);
    ui::set_text(root, id::NAME, &choice.name);
    ui::set_text(root, id::KEY, &choice.key);
    ui::set_text(root, id::RELAY, &choice.relay);
    ui::set_text(root, id::CORE, &choice.core);
}

/// An access line pasted in: its fields filled in (and the line taken out, so that the key
/// is not there twice); one that does not read says why.
fn take_access(root: &mut Control) -> Option<String> {
    let line = ui::text(root, id::ACCESS).trim().to_string();
    if line.is_empty() {
        return None;
    }
    match Access::parse(&line) {
        Ok(a) => {
            show(root, &CoreChoice::from_access(&a));
            ui::set_text(root, id::ACCESS, "");
            None
        }
        Err(e) => Some(i18n::tr!(t::BAD_ACCESS, &e.to_string())),
    }
}

/// The fields of the other computer only for it; OK only for a choice without problem, whose
/// problem shows in place of the note.
fn update(root: &mut Control) {
    let bad_access = if ui::checked(root, id::REMOTE) { take_access(root) } else { None };
    let choice = read(root);
    for f in [
        id::ACCESS_LABEL,
        id::ACCESS,
        id::QR_PICTURE,
        id::ADDRESS_LABEL,
        id::ADDRESS,
        id::NAME_LABEL,
        id::NAME,
        id::RELAY_LABEL,
        id::RELAY,
        id::CORE_LABEL,
        id::CORE,
        id::KEY_LABEL,
        id::KEY,
    ] {
        ui::set_enabled(root, f, choice.remote);
    }
    let problem = problem(&choice);
    let note = match (&bad_access, problem) {
        (Some(why), _) => why.clone(),
        (None, p) => p.unwrap_or(t::NOTE).text().to_string(),
    };
    ui::set_caption(root, id::NOTE, &note);
    ui::set_enabled(root, id::OK, problem.is_none() && bad_access.is_none());
}

/// The access line of the QR code in the picture file `path`; why not, as the user is told.
fn access_of_picture(path: &std::path::Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let picture =
        widgets::glyph::Glyph::from_picture(&data).ok_or_else(|| t::NO_QR.text().to_string())?;
    let (w, h) = (picture.width as usize, picture.height as usize);
    let grey = |x: usize, y: usize| {
        let c = picture.pixels[y * w + x].unwrap_or(widgets::color::Rgb::new(255, 255, 255));
        ((u32::from(c.r()) * 30 + u32::from(c.g()) * 59 + u32::from(c.b()) * 11) / 100) as u8
    };
    paxon_core::access::read_qr(w, h, grey).ok_or_else(|| t::NO_QR.text().to_string())
}

impl Dialog for CoreDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        // QR picture: its access line as if pasted in
        let mut problem = None;
        if matches!(event, Event::Click(n) if n == id::QR_PICTURE) {
            let dir = dirs::picture_dir().or_else(dirs::download_dir).unwrap_or_default();
            if let Some(path) = app.ui.host.pick_file(t::QR_TITLE.text(), &dir, t::QR_FILTER.text())
            {
                match access_of_picture(&path) {
                    Ok(line) => ui::set_text(cx.root(), id::ACCESS, &line),
                    Err(e) => problem = Some(e),
                }
            }
        }
        if matches!(event, Event::Change(_) | Event::Click(_)) {
            update(cx.root());
        }
        if let Some(p) = problem {
            ui::set_caption(cx.root(), id::NOTE, &p);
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
        show(&mut d, &choice);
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
        let ok = CoreChoice {
            remote: true,
            address: "pi:40259".into(),
            name: "laptop".into(),
            key,
            ..CoreChoice::default()
        };
        assert_eq!(problem(&ok), None);
        assert_eq!(problem(&CoreChoice::default()), None);
        let bad = |c: CoreChoice| problem(&c);
        // without a port: proto::DEFAULT_PORT
        assert_eq!(bad(CoreChoice { address: "pi".into(), ..ok.clone() }), None);
        assert_eq!(bad(CoreChoice { address: "::1".into(), ..ok.clone() }), None);
        assert_eq!(bad(CoreChoice { address: ":1".into(), ..ok.clone() }), Some(t::BAD_ADDRESS));
        assert_eq!(bad(CoreChoice { address: "pi:x".into(), ..ok.clone() }), Some(t::BAD_ADDRESS));
        assert_eq!(bad(CoreChoice { address: "pi:0".into(), ..ok.clone() }), Some(t::BAD_ADDRESS));
        assert_eq!(bad(CoreChoice { address: "[::1]:5".into(), ..ok.clone() }), None);
        assert_eq!(bad(CoreChoice { name: " ".into(), ..ok.clone() }), Some(t::NO_NAME));
        assert_eq!(bad(CoreChoice { key: "12ab".into(), ..ok.clone() }), Some(t::BAD_KEY));
        // through a relay: no address needed, but the core ID
        let core = "6m3jrlmhm7cphmsmkvyib7j4se".to_string();
        let relayed = CoreChoice {
            address: String::new(),
            relay: "wss://relay.example.org".into(),
            core: core.clone(),
            ..ok.clone()
        };
        assert_eq!(problem(&relayed), None);
        assert_eq!(bad(CoreChoice { core: "x".into(), ..relayed.clone() }), Some(t::BAD_CORE));
        assert_eq!(
            bad(CoreChoice { relay: "relay".into(), ..relayed.clone() }),
            Some(t::BAD_RELAY)
        );
        assert_eq!(bad(CoreChoice { relay: String::new(), ..relayed }), Some(t::BAD_ADDRESS));
        // the local core needs none of it
        assert_eq!(bad(CoreChoice { remote: false, address: "x".into(), ..ok }), None);
    }
}
