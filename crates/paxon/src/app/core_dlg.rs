//! The core switcher, Add another computer, and Manage, Change access: a core on another
//! computer, reached at its address or through its relay, from its access line (pasted in, a
//! QR picture, or on the clipboard when the dialog opens) or typed By hand. OK tries it first
//! ([`crate::link::CoreChoice::try_core`], on a thread of its own): reached, it goes into the
//! switcher's favourites with its short name (empty: the name of its computer,
//! [`crate::link::Favorites`]) and is taken at once (`core_switch.rs`) and from then on at
//! every start ([`crate::link::CoreChoice`], next to the settings); not reached, the dialog
//! says why and offers to add it all the same (not for a key it does not know). Change access
//! gives a favourite of Manage its new access the same way, in Manage's copy.

use std::sync::{Arc, Mutex, PoisonError};

use widgets::Control;
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow, FormId};

use crate::forms::core_connection::{self as form, id};
use crate::link::{ConnectError, CoreChoice, Favorite, Favorites, Tried, default_label};
use i18n::form::core_connection as t;
use paxon_link::access::Access;

use super::App;
use super::dialogs::Dialog;
use super::ui;
use crate::Forms;
use crate::controls::set_visible;

/// Tries a core on another computer beside the window ([`super::ui::Host::core_tryer`]) and
/// hands what came of it to its argument.
pub type Tryer = Box<dyn FnOnce(Box<dyn FnOnce(Result<Tried, ConnectError>) + Send>) + Send>;

/// Where a try comes to.
type Slot = Arc<Mutex<Option<Result<Tried, ConnectError>>>>;

/// What the dialog is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Add another computer.
    Add,
    /// Change access of the favourite `index` of Manage (`manage`).
    Change { manage: FormId, index: usize },
}

/// The open dialog.
struct CoreDialog {
    mode: Mode,
    /// The short name was put in by the dialog (from the access line), not typed: the name the
    /// core tells takes its place.
    short_auto: bool,
    /// The access line came from the clipboard (until a field is changed).
    from_clipboard: bool,
    /// The fields of By hand are shown.
    by_hand: bool,
    /// A try under way.
    trying: Option<Slot>,
    /// The try reached the core: what it told (OK takes it).
    tried: Option<Tried>,
    /// The try failed: why, and whether the core may be taken all the same.
    failed: Option<(String, bool)>,
    /// Add anyway or Apply anyway was pressed.
    anyway: bool,
    /// The core speaks another version of the protocol: a browser has a page of its own for it.
    other_page: bool,
}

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
    if address.is_empty() && relay.is_empty() && choice.key().is_some() {
        // an access line of a core without a relay: a page has no way to it by its address
        Some(if cfg!(target_family = "wasm") { t::NO_RELAY } else { t::NO_ADDRESS })
    } else if !valid && !(address.is_empty() && !relay.is_empty()) {
        Some(t::BAD_ADDRESS)
    } else if !relay.is_empty() && paxon_link::relay::parse_url(relay).is_err() {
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
        remote: true,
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

/// Nothing typed or taken in yet.
fn empty(choice: &CoreChoice) -> bool {
    [&choice.address, &choice.name, &choice.key, &choice.relay, &choice.core]
        .iter()
        .all(|f| f.is_empty())
}

/// What the access line holds, as the line below it says: the address, the relay, the key's
/// name; empty while there is none of it.
fn holds(choice: &CoreChoice) -> String {
    let mut parts = Vec::new();
    if !choice.address.is_empty() {
        let at = paxon_link::transport::shown(&choice.address);
        parts.push(i18n::tr!(t::HOLDS_ADDRESS, &at));
    }
    if !choice.relay.is_empty() {
        parts.push(i18n::tr!(t::HOLDS_RELAY, &choice.relay));
    }
    if !choice.name.is_empty() {
        parts.push(i18n::tr!(t::HOLDS_KEY, &choice.name));
    }
    if parts.is_empty() { String::new() } else { i18n::tr!(t::HOLDS, &parts.join(" · ")) }
}

/// Why a try failed, as the dialog says it, and whether the core may be taken all the same
/// (not with a key it does not know: that does not get better).
fn failure(e: &ConnectError) -> (String, bool) {
    match e {
        ConnectError::UnknownKey { .. } => (t::UNKNOWN_KEY.text().to_string(), false),
        ConnectError::Version { newer, protocol, program, .. } => {
            let which = if program.is_empty() { protocol.to_string() } else { program.clone() };
            let why =
                if *newer { i18n::tr!(t::NEWER, &which) } else { i18n::tr!(t::OLDER, &which) };
            (why, true)
        }
        e => (i18n::tr!(t::UNREACHABLE, &e.to_string()), true),
    }
}

impl CoreDialog {
    fn new(mode: Mode) -> CoreDialog {
        CoreDialog {
            mode,
            short_auto: false,
            from_clipboard: false,
            by_hand: false,
            trying: None,
            tried: None,
            failed: None,
            anyway: false,
            other_page: false,
        }
    }

    /// An access line pasted in: its fields filled in (and the line taken out, so that the key
    /// is not there twice), the short name too while there is none; one that does not read
    /// says why.
    fn take_access(&mut self, root: &mut Control) -> Option<String> {
        let line = ui::text(root, id::ACCESS).trim().to_string();
        if line.is_empty() {
            return None;
        }
        match Access::parse(&line) {
            Ok(a) => {
                let choice = CoreChoice::from_access(&a);
                show(root, &choice);
                ui::set_text(root, id::ACCESS, "");
                if ui::text(root, id::SHORT_NAME).trim().is_empty() {
                    ui::set_text(root, id::SHORT_NAME, &default_label(&choice, ""));
                    self.short_auto = true;
                }
                None
            }
            Err(e) => Some(i18n::tr!(t::BAD_ACCESS, &e.to_string())),
        }
    }

    /// The note, what the line holds and the buttons as things are: OK only for a core
    /// without problem and while no try is under way; once one failed, Add anyway (Apply
    /// anyway) in its place where that is allowed.
    fn update(&mut self, root: &mut Control) {
        let bad_access = self.take_access(root);
        let choice = read(root);
        let problem = problem(&choice);
        ui::set_caption(root, id::HOLDS, &holds(&choice));
        let change = matches!(self.mode, Mode::Change { .. });
        let anyway = if change { t::ANYWAY_CHANGE } else { t::ANYWAY_ADD };
        let note = if self.trying.is_some() {
            t::TRYING.text().to_string()
        } else if let Some((why, may)) = &self.failed {
            if *may { format!("{why} {}", anyway.text()) } else { why.clone() }
        } else if let Some(why) = &bad_access {
            why.clone()
        } else if let Some(p) = problem.filter(|_| !empty(&choice)) {
            p.text().to_string()
        } else if self.from_clipboard {
            // (a page has it from its address)
            let page = cfg!(target_family = "wasm");
            (if page { t::FROM_ADDRESS } else { t::FROM_CLIPBOARD }).text().to_string()
        } else if change {
            t::NOTE_CHANGE.text().to_string()
        } else {
            t::NOTE.text().to_string()
        };
        ui::set_caption(root, id::NOTE, &note);
        let may = self.failed.as_ref().is_some_and(|(_, may)| *may);
        set_visible(root, id::OK, !may);
        set_visible(root, id::ANYWAY, may);
        ui::set_default(root, id::OK, !may);
        ui::set_default(root, id::ANYWAY, may);
        let ready = problem.is_none() && bad_access.is_none() && self.trying.is_none();
        ui::set_enabled(root, id::OK, ready && self.failed.is_none());
    }

    /// By hand: its fields shown or not, the dialog as much higher or lower.
    fn set_by_hand(&mut self, cx: &mut Context, form_id: FormId, on: bool) {
        self.by_hand = on;
        let Some(root) = cx.get(form_id) else { return };
        for name in form::HAND {
            set_visible(root, name, on);
        }
        let caption = if on { t::BY_HAND_LESS } else { t::BY_HAND };
        ui::set_caption(root, id::BY_HAND, caption.text());
        let h = form::HEIGHT - if on { 0 } else { form::HAND_HEIGHT };
        cx.set_form_size(form_id, form::WIDTH, h);
    }

    /// OK: the core tried on a thread of its own; the dialog stays open meanwhile.
    fn start_try(&mut self, app: &mut App, root: &Control) {
        let tryer = app.ui.host.core_tryer(&read(root));
        let slot: Slot = Arc::new(Mutex::new(None));
        let (into, wake) = (slot.clone(), app.wake.clone());
        let spawned = portable::work("core try", move || {
            tryer(Box::new(move |tried| {
                *into.lock().unwrap_or_else(PoisonError::into_inner) = Some(tried);
                wake();
            }));
        });
        match spawned {
            Ok(()) => self.trying = Some(slot),
            Err(e) => self.failed = Some(failure(&ConnectError::Other(e.to_string()))),
        }
    }

    /// The short name the core goes into the list with: the one typed, else (and in place of
    /// one the dialog put in) the name of its computer, else one of its address.
    fn label(&self, root: &Control, choice: &CoreChoice) -> String {
        let typed = ui::text(root, id::SHORT_NAME).trim().to_string();
        let told = self.tried.as_ref().map_or("", |t| t.computer.trim());
        if !typed.is_empty() && !(self.short_auto && !told.is_empty()) {
            typed
        } else {
            default_label(choice, told)
        }
    }
}

impl Dialog for CoreDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let form_id = cx.form();
        // QR picture: its access line as if pasted in
        let mut picture_problem = None;
        match event {
            Event::Click(n) if n == id::QR_PICTURE => {
                let dir = dirs::picture_dir().or_else(dirs::download_dir).unwrap_or_default();
                let picked = app.ui.host.pick_file(t::QR_TITLE.text(), &dir, t::QR_FILTER.text());
                if let Some(path) = picked {
                    match access_of_picture(&path) {
                        Ok(line) => {
                            ui::set_text(cx.root(), id::ACCESS, &line);
                            self.from_clipboard = false;
                            self.failed = None;
                        }
                        Err(e) => picture_problem = Some(e),
                    }
                }
            }
            Event::Click(n) if n == id::BY_HAND => self.set_by_hand(cx, form_id, !self.by_hand),
            Event::Click(n) if n == id::ANYWAY => {
                self.anyway = true;
                return Flow::Close(DialogResult::Ok);
            }
            Event::Close(DialogResult::Ok) => {
                let root = cx.root();
                let ready = problem(&read(root)).is_none() && self.take_access(root).is_none();
                if ready && self.trying.is_none() && self.failed.is_none() {
                    self.start_try(app, cx.root());
                }
                self.update(cx.root());
                return Flow::StayOpen;
            }
            Event::Change(n) => {
                if n == id::SHORT_NAME {
                    self.short_auto = false;
                } else {
                    // another core than the one tried: no answer counts
                    self.from_clipboard = false;
                    self.trying = None;
                    self.failed = None;
                }
            }
            _ => {}
        }
        if matches!(event, Event::Change(_) | Event::Click(_)) {
            self.update(cx.root());
        }
        if let Some(p) = picture_problem {
            ui::set_caption(cx.root(), id::NOTE, &p);
        }
        Flow::Continue
    }

    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        let Some(settings) = app.config_path.clone() else { return };
        let choice = read(root);
        let taken = self.tried.is_some() || self.anyway || self.other_page;
        if result != DialogResult::Ok || problem(&choice).is_some() || !taken {
            #[cfg(target_family = "wasm")]
            app.page_declined(cx);
            return;
        }
        let label = self.label(root, &choice);
        match self.mode {
            Mode::Add => {
                let mut favorites = Favorites::load(&settings);
                favorites.put(Favorite::of(&choice, &label));
                app.keep_favorites(cx, &favorites);
                // reached: the window goes over to it
                if self.tried.is_some() || self.other_page {
                    app.choose_core(cx, choice);
                }
            }
            Mode::Change { manage, index } => {
                app.change_favorite_access(cx, manage, index, Favorite::of(&choice, &label));
            }
        }
    }
}

/// The dialog's form, without the fields of By hand.
fn core_dialog_form(forms: &Forms, cx: &mut Context) -> Option<Control> {
    let mut d = match forms.live_form(id::FORM, Some(0), cx.fonts()) {
        Ok(d) => d,
        Err(e) => {
            crate::log::error(format_args!("{}: {e}", id::FORM));
            return None;
        }
    };
    for name in form::HAND {
        set_visible(&mut d, name, false);
    }
    d.set_size(form::WIDTH, form::HEIGHT - form::HAND_HEIGHT, cx.fonts());
    Some(d)
}

/// The access line of the QR code in the picture file `path`; why not, as the user is told.
fn access_of_picture(path: &std::path::Path) -> Result<String, String> {
    let data = portable::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let picture =
        widgets::glyph::Glyph::from_picture(&data).ok_or_else(|| t::NO_QR.text().to_string())?;
    let (w, h) = (picture.width as usize, picture.height as usize);
    let grey = |x: usize, y: usize| {
        let c = picture.pixels[y * w + x].unwrap_or(widgets::color::Rgb::new(255, 255, 255));
        ((u32::from(c.r()) * 30 + u32::from(c.g()) * 59 + u32::from(c.b()) * 11) / 100) as u8
    };
    paxon_link::access::read_qr(w, h, grey).ok_or_else(|| t::NO_QR.text().to_string())
}

impl App {
    /// The core switcher, Add another computer: an access line on the clipboard is taken in.
    pub(super) fn open_core_connection(&mut self, forms: &Forms, cx: &mut Context) {
        if self.config_path.is_none() {
            return;
        }
        let clip = self.ui.host.clipboard_text().map(|s| s.trim().to_string());
        self.add_core(forms, cx, clip);
    }

    /// A page is given the access `line` with its address while it runs.
    #[cfg(target_family = "wasm")]
    pub fn page_access(&mut self, forms: &Forms, cx: &mut Context, line: String) {
        let Some((form_id, d)) = self.dialogs.find_mut::<CoreDialog>() else {
            return self.add_core(forms, cx, Some(line));
        };
        (d.from_clipboard, d.trying, d.failed) = (true, None, None);
        if let Some(root) = cx.get(form_id) {
            ui::set_text(root, id::ACCESS, &line);
            d.update(root);
        }
    }

    /// Add another computer with the access line `clip`, if it is one.
    pub(super) fn add_core(&mut self, forms: &Forms, cx: &mut Context, clip: Option<String>) {
        let line = clip.filter(|s| s.starts_with("paxon://") && Access::parse(s).is_ok());
        let Some(mut d) = core_dialog_form(forms, cx) else { return };
        let mut dialog = CoreDialog::new(Mode::Add);
        if let Some(line) = &line {
            ui::set_text(&mut d, id::ACCESS, line);
            dialog.from_clipboard = true;
        }
        dialog.update(&mut d);
        self.dialogs.show_modal(cx, d, dialog);
    }

    /// Manage, Change access of the favourite `index` (Manage is `manage`): the dialog with its
    /// short name and access.
    pub(super) fn open_change_access(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        manage: FormId,
        favorite: &Favorite,
        index: usize,
    ) {
        let Some(mut d) = core_dialog_form(forms, cx) else { return };
        ui::set_text(&mut d, id::SHORT_NAME, &favorite.label);
        show(&mut d, &favorite.choice());
        if let Some(w) = d.window_mut() {
            w.caption = t::TITLE_CHANGE.text().to_string();
        }
        ui::set_caption(&mut d, id::ANYWAY, t::KEEP_ANYWAY.text());
        let mut dialog = CoreDialog::new(Mode::Change { manage, index });
        dialog.update(&mut d);
        self.dialogs.show_modal(cx, d, dialog);
    }

    /// With a wake: the answer of a try under way. Reached, the dialog closes with OK (the
    /// core is taken); not reached, it says why.
    pub(super) fn core_dialog_wake(&mut self, cx: &mut Context) {
        let Some((form_id, d)) = self.dialogs.find_mut::<CoreDialog>() else { return };
        let Some(slot) = &d.trying else { return };
        let Some(answer) = slot.lock().unwrap_or_else(PoisonError::into_inner).take() else {
            return;
        };
        d.trying = None;
        match answer {
            Ok(tried) => {
                d.tried = Some(tried);
                cx.close(form_id, DialogResult::Ok);
            }
            Err(ConnectError::Version { .. }) if cfg!(target_family = "wasm") => {
                d.other_page = true;
                cx.close(form_id, DialogResult::Ok);
            }
            Err(e) => {
                crate::log::error(format_args!("core try: {e}"));
                d.failed = Some(failure(&e));
                if let Some(root) = cx.get(form_id) {
                    d.update(root);
                }
            }
        }
    }

    /// A try under way in Add another computer (tests wait for its answer).
    #[cfg(test)]
    pub(super) fn core_trying(&mut self) -> bool {
        self.dialogs.find_mut::<CoreDialog>().is_some_and(|(_, d)| d.trying.is_some())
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
        assert_eq!(bad(CoreChoice { relay: String::new(), ..relayed }), Some(t::NO_ADDRESS));
        // the local core needs none of it
        assert_eq!(bad(CoreChoice { remote: false, address: "x".into(), ..ok }), None);
    }

    /// The line below the access line names what it holds.
    #[test]
    fn the_dialog_says_what_the_access_line_holds() {
        assert_eq!(holds(&CoreChoice::default()), "");
        let c = CoreChoice {
            address: "192.168.0.34:7040".into(),
            relay: "wss://relay.paxon.app".into(),
            name: "laptop".into(),
            ..CoreChoice::default()
        };
        assert_eq!(
            holds(&c),
            "Enthält: Adresse 192.168.0.34:7040 · Relay wss://relay.paxon.app · Schlüssel „laptop“"
        );
    }

    /// A key the core does not know cannot be taken all the same; anything else can.
    #[test]
    fn only_an_unknown_key_cannot_be_taken_all_the_same() {
        let (why, may) = failure(&ConnectError::UnknownKey { at: "pi:7040".into() });
        assert!(!may && why.contains("kennt diesen Schlüssel nicht"), "{why}");
        let (why, may) = failure(&ConnectError::Other("pi:7040: refused".into()));
        assert!(may && why.contains("(pi:7040: refused)"), "{why}");
        let old = ConnectError::Version {
            at: "pi".into(),
            newer: false,
            protocol: 1,
            program: "4.0.4020".into(),
        };
        let (why, may) = failure(&old);
        assert!(may && why.contains("zu alt") && why.contains("4.0.4020"), "{why}");
    }
}
