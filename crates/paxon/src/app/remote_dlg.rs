//! The core switcher, Reachable from other computers: whether other computers reach the core
//! in the local network (`general.listen`; the address itself under More; the core listens
//! there at once and tells how others reach it, [`Reach`]), the relay it is reached through
//! from outside (`general.relay`, the user's consent; the core follows it at once; another
//! relay under More) and the computers it lets in, with when they connected last: allowed in
//! a window of its own that shows the new computer's access line as a QR code and as text
//! ([`Command::AddClient`]), and blocked ([`Command::RemoveClient`]). All of it is that of the
//! core the window works with, on another computer too; what would shut the window out there
//! is asked first (`remote_cut.rs`). Running without a window: how Paxon runs, one of four ways
//! ([`Running`]: with the window, on after it with `general.core_keep_running`, as the user's
//! or the computer's service, `core_service.rs`), how it runs now and what the way chosen
//! means; done at OK or Apply. With a core on another computer only the first two (a
//! setting of that core), and nothing while it runs as a service. More windows on it
//! (`general.more_windows`) and the core stopped. The servers for other programs have pages of
//! their own (`program_servers.rs`).

use paxcore::{Command, Reach, RelayInfo, RemoteClient, RequestId};
use paxon_link::clients::same_name;
use widgets::Control;
use widgets::input::Event;
use widgets::lists::{Row, selected_row};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use crate::forms::remote_access::id;
use i18n::form::remote_access as t;

use super::App;
use super::core_service::Running;
use super::core_switcher::plain;
use super::dialogs::Dialog;
use super::program_servers::ServerPages;
use super::remote_cut::{self, Access};
use super::ui;
use crate::Forms;

/// The open dialog: the clients as the core last told them, and why the keys cannot be
/// managed from here (None: they can; not on a core of before on another computer).
pub(super) struct RemoteDialog {
    /// The servers for other programs.
    pub(super) programs: ServerPages,
    clients: Vec<RemoteClient>,
    cannot: Option<String>,
    /// How the core's relay link stands, as told.
    relay: String,
    relay_info: Option<RelayInfo>,
    /// How other computers reach the core, as told (None: not told, or an older core).
    reach: Option<Reach>,
    /// The core has answered (with `reach` or, an older one, without).
    told: bool,
    /// The address for other computers when the dialog was opened (an older core listens
    /// there until its next start).
    started: String,
    /// The address and the relay are shown (More).
    more: bool,
    /// How Paxon runs, as set up when the dialog was opened (or last applied).
    running: Running,
    /// The name of the core on another computer the window works with (None: this computer's).
    remote: Option<String>,
    /// That core runs as a service: nothing to choose here.
    remote_service: bool,
    /// PaxNet is switched on: the core goes on without a window.
    paxnet: bool,
    /// The computer's service may be chosen: the window has the default settings, which it
    /// takes over.
    system_allowed: bool,
}

/// The four ways and their buttons.
const WAYS: [(&str, Running); 4] = [
    (id::RUN_WINDOW, Running::Window),
    (id::RUN_BACKGROUND, Running::Background),
    (id::RUN_USER, Running::User),
    (id::RUN_SYSTEM, Running::System),
];

/// The way chosen in `root`.
fn chosen(root: &Control) -> Option<Running> {
    WAYS.iter().find(|(c, _)| ui::checked(root, c)).map(|&(_, r)| r)
}

/// Allow a computer: its name, then its access line (closes with Close).
struct AllowDialog {
    /// The computers allowed so far (a name given again replaces its key).
    names: Vec<String>,
    /// The name the core was asked to allow, until it answers.
    adding: Option<(RequestId, String)>,
    /// The access line of the computer just allowed.
    line: Option<String>,
}

impl AllowDialog {
    /// Asks the core for the key of `name`.
    fn add(&mut self, app: &mut App, name: String) {
        let request = app.new_request();
        self.adding = Some((request, name.clone()));
        app.core.send(Command::AddClient { request, name });
    }

    fn update(&self, root: &mut Control) {
        use crate::forms::allow_client::id as a;
        let name = ui::text(root, a::NAME).trim().to_string();
        ui::set_enabled(root, a::ALLOW, !name.is_empty() && self.adding.is_none());
        ui::set_enabled(root, a::COPY, self.line.is_some());
        ui::set_enabled(root, a::LINE, self.line.is_some());
    }
}

impl Dialog for AllowDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        use crate::forms::allow_client::id as a;
        use i18n::form::allow_client as ta;
        match event {
            Event::Click(n) if n == a::ALLOW && self.adding.is_none() => {
                let name = ui::text(cx.root(), a::NAME).trim().to_string();
                // (a new key for this window's own name: the one it has is no longer good)
                let own = self.names.iter().any(|n| same_name(n, &name)) && app.is_own_key(&name);
                if own {
                    let core = app.remote_core_name().unwrap_or_default();
                    let text = i18n::tr!(t::CUT_RENEW, &name, &core);
                    let form = cx.form();
                    app.ask_cut(forms, cx, &text, move |app, cx| {
                        app.with_dialog_at::<AllowDialog, _>(form, |app, d| {
                            d.add(app, name);
                            if let Some(root) = cx.get(form) {
                                d.update(root);
                            }
                        });
                    });
                } else if !name.is_empty() {
                    self.add(app, name);
                }
            }
            Event::Click(n) if n == a::COPY => {
                if let Some(line) = &self.line {
                    cx.copy_text(line);
                }
            }
            // another name: the line of the one before no longer stands
            Event::Change(n) if n == a::NAME => {
                let root = cx.root();
                let name = ui::text(root, a::NAME).trim().to_string();
                if self.line.take().is_some() {
                    ui::set_text(root, a::LINE, "");
                    if let Some(c) = root.find_mut(a::IMAGE) {
                        c.set_picture(Some(crate::forms::allow_client::blank()));
                    }
                }
                let note = if self.names.contains(&name) { ta::REPLACES } else { ta::NAME_NOTE };
                ui::set_caption(root, a::NOTE, note.text());
            }
            _ => {}
        }
        if matches!(event, Event::Change(_) | Event::Click(_)) {
            self.update(cx.root());
        }
        Flow::Continue
    }
}

/// The picture of `qr`: one pixel a module, black on white, with the quiet zone.
fn qr_picture(qr: &paxon_link::access::Qr) -> widgets::glyph::Glyph {
    use widgets::color::Rgb;
    let quiet = 4;
    let size = qr.width + 2 * quiet;
    let mut pixels = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            let dark = x >= quiet && y >= quiet && qr.is_dark(x - quiet, y - quiet);
            pixels.push(Some(if dark { Rgb::new(0, 0, 0) } else { Rgb::new(255, 255, 255) }));
        }
    }
    widgets::glyph::Glyph { width: size as i32, height: size as i32, pixels }
}

/// When the computer `c` connected last, as the list shows it: now, today with the time, or
/// the date and time of the regional settings.
fn last_text(c: &RemoteClient, now: &jiff::ZonedDateTime, locale: &locale::Locale) -> String {
    if c.connected {
        return t::CONNECTED_NOW.text().to_string();
    }
    let Ok(last) = c.last.parse::<jiff::Timestamp>() else { return t::NEVER.text().to_string() };
    let last = last.to_zoned_datetime(now.time_zone().clone());
    if last.date() == now.date() {
        format!("{}, {}", i18n::channel::TODAY.text(), locale.format("t", last.datetime()))
    } else {
        locale.format("ddddd, t", last.datetime())
    }
}

/// When the computer `c` was allowed, the date of the regional settings.
fn created_text(c: &RemoteClient, locale: &locale::Locale) -> String {
    match c.created.parse::<jiff::civil::Date>() {
        Ok(d) => locale.format("ddddd", d.at(0, 0, 0, 0)),
        Err(_) => c.created.clone(),
    }
}

/// The relay offered when the user turns it on.
const DEFAULT_RELAY: &str = "wss://relay.paxon.app";

/// The address for every network of the computer (port 7040, `proto::DEFAULT_PORT`).
const ALL_NETWORKS: &str = "0.0.0.0";

/// The address for other computers as the dialog `root` has it (empty: this computer only).
fn listen_of(root: &Control) -> String {
    if !ui::checked(root, id::NETWORK) {
        return String::new();
    }
    let a = ui::text(root, id::LISTEN).trim().to_string();
    if a.is_empty() { ALL_NETWORKS.into() } else { a }
}

/// Whether the address `listen` and the relay `relay` are the usual ones (shown without More).
fn usual(listen: &str, relay: &str) -> bool {
    let listen = paxon_link::transport::listen_address(listen);
    (listen.is_empty() || listen == paxon_link::transport::listen_address(ALL_NETWORKS))
        && (relay.is_empty() || relay == DEFAULT_RELAY)
}

/// The host of the public relay, whose privacy policy the dialog links to.
const PUBLIC_RELAY_HOST: &str = "relay.paxon.app";

/// The privacy policy on paxon.app in `lang`, at its part on the relay.
fn privacy_url(lang: i18n::Language) -> &'static str {
    use i18n::Language as L;
    match lang {
        L::German => "https://paxon.app/datenschutz.html#relay",
        L::English => "https://paxon.app/en/privacy.html#relay",
        L::French => "https://paxon.app/fr/confidentialite.html#relay",
        L::Spanish => "https://paxon.app/es/privacidad.html#relay",
        L::Italian => "https://paxon.app/it/privacy.html#relay",
        L::Portuguese => "https://paxon.app/pt/privacidade.html#relay",
        L::Dutch => "https://paxon.app/nl/privacy.html#relay",
    }
}

/// Whether the dialog `root` has the public relay turned on.
fn public_relay(root: &Control) -> bool {
    relay_of(root)
        .and_then(|url| paxon_link::relay::parse_url(&url).ok())
        .is_some_and(|u| u.host.eq_ignore_ascii_case(PUBLIC_RELAY_HOST))
}

/// The relay as the dialog `root` has it: None if the address does not read.
fn relay_of(root: &Control) -> Option<String> {
    if !ui::checked(root, id::RELAY) {
        return Some(String::new());
    }
    let url = ui::text(root, id::RELAY_URL).trim().to_string();
    paxon_link::relay::parse_url(&url).is_ok().then_some(url)
}

/// What the core says of its relay link.
fn relay_text(r: &RelayInfo) -> String {
    if r.url.is_empty() {
        String::new()
    } else if r.online {
        i18n::tr!(t::RELAY_ONLINE, &r.core_id)
    } else if !r.error.is_empty() {
        i18n::tr!(t::RELAY_OFFLINE, &r.error)
    } else {
        t::RELAY_CONNECTING.text().to_string()
    }
}

impl RemoteDialog {
    /// How other computers reach the core in the network, as far as the dialog `root` is
    /// concerned (nothing for this computer only).
    fn reach_text(&self, root: &Control) -> String {
        use paxon_link::transport::listen_address;
        if let Some(r) = self.reach.as_ref().filter(|r| r.fixed) {
            return i18n::tr!(t::REACH_FIXED, &r.listen);
        }
        let want = listen_address(&listen_of(root));
        match &self.reach {
            _ if want.is_empty() => String::new(),
            // an older core: from its next start
            None if self.told && want != listen_address(&self.started) => {
                t::REACH_LATER.text().to_string()
            }
            None => String::new(),
            Some(r) if r.listen != want => t::REACH_PENDING.text().to_string(),
            Some(r) if r.listening && r.addresses.is_empty() => i18n::tr!(t::REACH_PORT, r.port),
            Some(r) if r.listening => i18n::tr!(t::REACH_AT, r.addresses.join(", "), r.port),
            Some(r) => i18n::tr!(t::REACH_FAILED, &r.error),
        }
    }

    /// The client selected in the list.
    fn selected(&self, root: &Control) -> Option<&RemoteClient> {
        let i = root.find_list(id::CLIENTS).and_then(selected_row)?;
        self.clients.get(i)
    }

    /// The buttons for the computers only when there is something to do.
    /// The ways that can be chosen, and what the one chosen means.
    fn update_running(&self, root: &mut Control) {
        let local = self.remote.is_none();
        for (c, r) in WAYS {
            let on = match r {
                Running::Window | Running::Background => !self.remote_service,
                Running::User => local,
                Running::System => local && (self.system_allowed || self.running == r),
            };
            ui::set_enabled(root, c, on);
        }
        let note = self.running_note(chosen(root));
        ui::set_caption(root, id::RUN_NOTE, &note);
    }

    /// What the way `to` means: how it runs then, the service that goes, and where a service
    /// of a core on another computer is set up.
    fn running_note(&self, to: Option<Running>) -> String {
        use i18n::tr;
        if let Some(name) = &self.remote
            && self.remote_service
        {
            return tr!(t::RUN_REMOTE_SERVICE, name);
        }
        let data = paxon_base::paths::system_data().to_string_lossy().into_owned();
        let mut parts: Vec<String> = Vec::new();
        match to {
            Some(Running::Window) if self.paxnet => parts.push(t::RUN_WINDOW_PAXNET.text().into()),
            Some(Running::Window) => parts.push(t::RUN_WINDOW_NOTE.text().into()),
            Some(Running::Background) => parts.push(t::RUN_BACKGROUND_NOTE.text().into()),
            Some(Running::User) if self.running == Running::User => {
                parts.push(t::RUN_USER_IS.text().into())
            }
            Some(Running::User) => parts.push(t::RUN_USER_NOTE.text().into()),
            Some(Running::System) if self.running == Running::System => {
                parts.push(tr!(t::RUN_SYSTEM_IS, &data))
            }
            Some(Running::System) => {
                parts.push(tr!(t::RUN_SYSTEM_NOTE, &data));
                if let Some(group) = service_group() {
                    parts.push(tr!(t::RUN_SYSTEM_GROUP, group));
                }
                if cfg!(target_os = "macos") {
                    parts.push(t::RUN_SYSTEM_NO_SOUND.text().into());
                }
            }
            None => {}
        }
        if self.remote.is_none()
            && self.running.scope().is_some()
            && to.is_some_and(|to| to != self.running)
        {
            parts.push(t::RUN_REMOVE.text().into());
        }
        if let Some(name) = &self.remote {
            parts.push(tr!(t::RUN_REMOTE, name));
        }
        parts.join(" ")
    }

    /// Whether the dialog `root` can be applied.
    fn usable(&self, root: &Control) -> bool {
        relay_of(root).is_some() && self.programs.usable(root)
    }

    fn update(&self, root: &mut Control) {
        self.update_running(root);
        let can = self.cannot.is_none();
        let selected = self.selected(root).is_some();
        ui::set_enabled(root, id::ALLOW, can);
        ui::set_enabled(root, id::REMOVE, can && selected);
        // the address: fixed on the core's command line, else changed here
        let fixed = self.reach.as_ref().is_some_and(|r| r.fixed);
        ui::set_enabled(root, id::ONLY_HERE, !fixed);
        ui::set_enabled(root, id::NETWORK, !fixed);
        ui::set_enabled(root, id::LISTEN, !fixed && ui::checked(root, id::NETWORK));
        let text = self.reach_text(root);
        ui::set_caption(root, id::REACH, &text);
        for c in [id::LISTEN, id::RELAY_URL] {
            crate::controls::set_visible(root, c, self.more);
        }
        crate::controls::set_visible(root, id::MORE, !self.more);
        let on = ui::checked(root, id::RELAY);
        ui::set_enabled(root, id::RELAY_URL, on);
        let readable = relay_of(root).is_some();
        let state = if readable { self.relay.as_str() } else { t::BAD_RELAY.text() };
        ui::set_caption(root, id::RELAY_STATE, state);
        let public = public_relay(root);
        if let Some(c) = root.find_mut(id::RELAY_PRIVACY) {
            c.visible = public;
        }
        self.programs.update(root);
        let usable = self.usable(root);
        ui::set_enabled(root, id::OK, usable);
        ui::set_enabled(root, id::APPLY, usable);
    }
}

/// The group whose members work with the computer's service (K-11), where there is one.
fn service_group() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some(paxon_base::paths::MAC_ACCOUNT)
    } else if cfg!(target_os = "linux") {
        Some(paxon_base::paths::LINUX_ACCOUNT)
    } else {
        None
    }
}

impl RemoteDialog {
    /// The settings of the dialog `root` into the program's and the core's; the way Paxon
    /// runs on this computer changed when another one is chosen.
    fn apply(&mut self, app: &mut App, root: &Control) {
        let to = chosen(root);
        let programs = self.programs.apply(root, &mut app.config.programs);
        if apply(app, root, to) || programs {
            app.persist();
        }
        if let Some(to) = to
            && self.remote.is_none()
            && to != self.running
        {
            app.change_running(self.running, to);
            self.running = to;
        }
    }

    /// Paxon runs as `running` after all: another way can be chosen again.
    pub(super) fn runs_as(&mut self, running: Running) {
        self.running = running;
    }

    /// What applying the dialog `root` would do to this window on a core on another computer,
    /// as a question: it loses its way there, or the core ends with its last window. None:
    /// nothing.
    fn cut(&self, app: &App, root: &Control) -> Option<String> {
        let name = self.remote.as_ref()?;
        let g = &app.config.general;
        let (listen, relay) = (listen_of(root), relay_of(root)?);
        let online = self.relay_info.as_ref().is_some_and(|r| r.online);
        let way = app.cuts_own_way(online, Access { listen: &listen, relay: &relay });
        let run = chosen(root) == Some(Running::Window) && g.core_keep_running && !self.paxnet;
        remote_cut::question(name, way, run)
    }

    /// Apply: applied at once, and how the core is reached then asked for.
    fn apply_now(&mut self, app: &mut App, root: &Control) {
        self.apply(app, root);
        let asked = app.new_request();
        self.programs.ask(asked, &*app.core);
        let request = app.new_request();
        app.core.send(Command::ListClients { request });
    }
}

/// Stops the core: the windows on its computer close when it has ended (`core_ended`).
fn stop(app: &mut App) {
    let sent = app.core.send(Command::Shutdown { keep_links: true });
    app.change_sent(sent);
}

/// Blocks the computer `name`.
fn block(app: &mut App, name: String) {
    let request = app.new_request();
    app.core.send(Command::RemoveClient { request, name });
}

/// The settings of the dialog `root` into the program's and the core's, with the way `to`
/// (on after the window or not); whether they are others.
fn apply(app: &mut App, root: &Control, to: Option<Running>) -> bool {
    let listen = listen_of(root);
    let relay = relay_of(root).unwrap_or_else(|| app.config.general.relay.clone());
    let keep_running = match to {
        Some(Running::Window) => false,
        Some(Running::Background) => true,
        _ => app.config.general.core_keep_running,
    };
    let more_windows = ui::checked(root, id::MORE_WINDOWS);
    let g = &mut app.config.general;
    let new = (listen, relay, keep_running, more_windows);
    let before = (&g.listen, &g.relay, g.core_keep_running, g.more_windows);
    let changed = before != (&new.0, &new.1, new.2, new.3);
    (g.listen, g.relay, g.core_keep_running, g.more_windows) = new;
    changed
}

impl Dialog for RemoteDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Click(n) if n == id::ALLOW && self.cannot.is_none() => {
                let names = self.clients.iter().map(|c| c.name.clone()).collect();
                app.open_allow(forms, cx, names);
            }
            // turned on: the relay offered if none is typed
            Event::Click(n) if n == id::RELAY => {
                let root = cx.root();
                if ui::checked(root, id::RELAY) && ui::text(root, id::RELAY_URL).trim().is_empty() {
                    ui::set_text(root, id::RELAY_URL, DEFAULT_RELAY);
                }
            }
            Event::Click(n) if n == id::RELAY_PRIVACY => {
                let url = privacy_url(i18n::language());
                if let Err(e) = app.ui.host.open_url(url) {
                    crate::log::error(format_args!("{url}: {e}"));
                }
            }
            Event::Click(n) if n == id::MORE => {
                self.more = true;
                self.update(cx.root());
                // (the button is gone)
                let to =
                    if ui::checked(cx.root(), id::NETWORK) { id::LISTEN } else { id::RELAY_URL };
                let form = cx.form();
                cx.set_focus(form, to);
            }
            // the network chosen: every network of the computer unless an address is given
            Event::Click(n) if n == id::NETWORK => {
                let root = cx.root();
                if ui::text(root, id::LISTEN).trim().is_empty() {
                    ui::set_text(root, id::LISTEN, ALL_NETWORKS);
                }
            }
            Event::Click(n) if n == id::APPLY && self.usable(cx.root()) => {
                match self.cut(app, cx.root()) {
                    None => self.apply_now(app, cx.root()),
                    Some(text) => {
                        let form = cx.form();
                        app.ask_cut(forms, cx, &text, move |app, cx| {
                            app.with_dialog_at::<RemoteDialog, _>(form, |app, d| {
                                if let Some(root) = cx.get(form) {
                                    d.apply_now(app, root);
                                    d.update(root);
                                }
                            });
                        });
                    }
                }
            }
            // (once it is answered with Yes the dialog closes with OK, unasked)
            Event::Close(DialogResult::Ok) => {
                if let Some(text) = self.cut(app, cx.root()) {
                    let form = cx.form();
                    app.ask_cut(forms, cx, &text, move |_, cx| cx.close(form, DialogResult::Ok));
                    return Flow::StayOpen;
                }
            }
            Event::Click(n) if n == id::STOP => match &self.remote {
                Some(name) => {
                    let text = i18n::tr!(t::CUT_STOP, name);
                    app.ask_cut(forms, cx, &text, |app, _| stop(app));
                }
                None => stop(app),
            },
            Event::Click(n) if n == id::REMOVE && self.cannot.is_none() => {
                if let Some(name) = self.selected(cx.root()).map(|c| c.name.clone()) {
                    if app.is_own_key(&name) {
                        let core = self.remote.clone().unwrap_or_default();
                        let text = i18n::tr!(t::CUT_BLOCK, &name, &core);
                        app.ask_cut(forms, cx, &text, |app, _| block(app, name));
                    } else {
                        block(app, name);
                    }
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
        mut self: Box<Self>,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        if result == DialogResult::Ok {
            self.apply(app, root);
        }
    }
}

impl App {
    /// Allow a computer; `names`: the computers allowed so far.
    fn open_allow(&mut self, forms: &Forms, cx: &mut Context, names: Vec<String>) {
        use crate::forms::allow_client::id as a;
        let mut d = match forms.live_form(a::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => return crate::log::error(format_args!("{}: {e}", a::FORM)),
        };
        let dialog = AllowDialog { names, adding: None, line: None };
        dialog.update(&mut d);
        self.dialogs.show_modal(cx, d, dialog);
    }

    /// The core switcher, Reachable from other computers.
    pub(super) fn open_remote_access(&mut self, forms: &Forms, cx: &mut Context) {
        let mut d = match forms.live_form(id::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => return crate::log::error(format_args!("{}: {e}", id::FORM)),
        };
        let g = &self.config.general;
        let listen = g.listen.trim().to_string();
        ui::set_checked(&mut d, id::ONLY_HERE, listen.is_empty());
        ui::set_checked(&mut d, id::NETWORK, !listen.is_empty());
        ui::set_text(&mut d, id::LISTEN, &listen);
        let more = !usual(&listen, &g.relay);
        ui::set_checked(&mut d, id::RELAY, !self.config.general.relay.is_empty());
        ui::set_text(&mut d, id::RELAY_URL, &self.config.general.relay);
        ui::set_checked(&mut d, id::MORE_WINDOWS, self.config.general.more_windows);
        // how Paxon runs: here as set up, on another computer as its setting and state say
        let link = self.core.link_state();
        let remote = link
            .as_ref()
            .is_some_and(|l| !l.local)
            .then(|| self.remote_core_name().unwrap_or_default());
        let state = self.ui.core_state.state.as_ref();
        let keep = self.config.general.core_keep_running;
        let running =
            if remote.is_some() { Running::without_service(keep) } else { Running::here(keep) };
        let remote_service =
            remote.is_some() && state.is_some_and(|s| s.run == paxcore::CoreRun::Service);
        if !remote_service {
            let c = WAYS.iter().find(|(_, r)| *r == running).map_or(id::RUN_WINDOW, |(c, _)| c);
            ui::set_checked(&mut d, c, true);
        }
        // whose access: that of a core on another computer says so
        if let Some(name) = &remote {
            if let Some(w) = d.window_mut() {
                w.caption = format!("{} – {name}", w.caption);
            }
            let name = plain(name);
            for (c, text) in [
                (id::ONLY_HERE, i18n::tr!(t::ONLY_HERE_AT, &name)),
                (id::RELAY_NOTE, i18n::tr!(t::RELAY_NOTE_AT, &name)),
                (id::RUN_HEAD, i18n::tr!(t::RUN_HEAD_AT, &name)),
                (id::STOP_NOTE, i18n::tr!(t::STOP_NOTE_AT, &name)),
            ] {
                ui::set_caption(&mut d, c, &text);
            }
        }
        let connected = link.as_ref().is_some_and(|l| l.connected);
        let now = match state {
            _ if !connected => Some(i18n::main::STATE_LOST.text().to_string()),
            Some(s) => Some(super::core_state::run_line(s, portable::time::Instant::now())),
            None => None,
        };
        let now = now.map(|n| i18n::tr!(t::RUN_NOW, &n)).unwrap_or_default();
        ui::set_caption(&mut d, id::RUN_NOW, &now);
        #[cfg(not(target_family = "wasm"))]
        let system_allowed =
            self.config_path.as_ref().is_some_and(|p| crate::link::service_settings(p).is_some());
        #[cfg(target_family = "wasm")]
        let system_allowed = false;
        ui::set_enabled(&mut d, id::STOP, link.is_some());
        // a core of before lets only the window on its own computer manage the keys
        let cannot = remote
            .as_ref()
            .filter(|_| !self.core.keys_from_afar())
            .map(|name| i18n::tr!(t::NOT_HERE, &plain(name)));
        if let Some(why) = &cannot {
            ui::set_caption(&mut d, id::NOTE, why);
        }
        let programs = self.server_pages(&mut d, remote.as_deref());
        let dialog = RemoteDialog {
            programs,
            clients: Vec::new(),
            cannot,
            relay: String::new(),
            relay_info: None,
            reach: None,
            told: false,
            started: listen,
            more,
            running,
            remote,
            remote_service,
            paxnet: self.config.runs_paxnet(),
            system_allowed,
        };
        dialog.update(&mut d);
        self.dialogs.show_modal(cx, d, dialog);
        let request = self.new_request();
        self.core.send(Command::ListClients { request });
        self.ask_program_servers();
    }

    /// The core is connected anew: no answer comes to what the windows asked before. The
    /// computers are asked for again; a computer to be allowed is not, as the core may have
    /// allowed it.
    pub(super) fn clients_lost(&mut self, cx: &mut Context, text: &str) {
        let adding = self.dialogs.find_mut::<AllowDialog>().and_then(|(_, a)| a.adding.take());
        if adding.is_some() {
            self.allowed(cx, None, text);
        }
        if self.dialogs.find_mut::<RemoteDialog>().is_some() {
            let request = self.new_request();
            self.core.send(Command::ListClients { request });
        }
    }

    /// The core has told the clients' keys (answering this window: the dialog asked).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn clients_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        clients: Vec<RemoteClient>,
        key: Option<String>,
        error: String,
        relay: Option<RelayInfo>,
        reach: Option<Reach>,
    ) {
        // (not the answer to another question of the windows)
        let adding = self
            .dialogs
            .find_mut::<AllowDialog>()
            .and_then(|(_, a)| a.adding.take_if(|(asked, _)| *asked == request))
            .map(|(_, name)| name);
        let Some((form, d)) = self.dialogs.find_mut::<RemoteDialog>() else { return };
        d.told = true;
        d.reach = reach;
        let Some(root) = cx.get(form) else { return };
        let (now, locale) = (jiff::ZonedDateTime::now(), locale::current());
        if let Some(lv) = root.find_list_mut(id::CLIENTS) {
            lv.rows = clients
                .iter()
                .map(|c| {
                    let (last, created) = (last_text(c, &now, &locale), created_text(c, &locale));
                    Row::new([c.name.as_str(), last.as_str(), created.as_str()])
                })
                .collect();
        }
        d.clients = clients;
        d.relay = relay.as_ref().map(relay_text).unwrap_or_default();
        if relay.is_some() {
            d.relay_info = relay;
        }
        // the line for the new computer: with the relay if the core is logged in at one
        let line = key.as_deref().and_then(paxon_link::access::Key::from_text).and_then(|k| {
            let name = adding.clone()?;
            let relay = d.relay_info.as_ref().filter(|r| !r.url.is_empty()).and_then(|r| {
                let core = r.core_id.parse().ok()?;
                Some((r.url.clone(), core))
            });
            let key = k.to_text().replace('-', "");
            Some(paxon_link::access::Access { name, key, relay, address: None }.to_line())
        });
        // a failed change: said in the window that asked for it
        let note = match &d.cannot {
            Some(why) => why.clone(),
            None if error.is_empty() || adding.is_some() => t::NOTE.text().to_string(),
            None => i18n::tr!(t::KEYS_FAILED, &error),
        };
        ui::set_caption(root, id::NOTE, &note);
        d.update(root);
        if adding.is_some() {
            self.allowed(cx, line, &error);
        }
    }

    /// The core has allowed the computer the window Allow a computer asked for (its access
    /// line), or not (`error`).
    fn allowed(&mut self, cx: &mut Context, line: Option<String>, error: &str) {
        use crate::forms::allow_client::id as a;
        use i18n::form::allow_client as ta;
        let Some((form, d)) = self.dialogs.find_mut::<AllowDialog>() else { return };
        let Some(root) = cx.get(form) else { return };
        match &line {
            Some(line) => {
                if let Some(code) = paxon_link::access::Qr::of(line)
                    && let Some(c) = root.find_mut(a::IMAGE)
                {
                    c.set_picture(Some(std::sync::Arc::new(qr_picture(&code).into())));
                }
                ui::set_text(root, a::LINE, line);
                ui::set_caption(root, a::NOTE, ta::NOTE.text());
            }
            None => {
                let error = if error.is_empty() { "?" } else { error };
                ui::set_caption(root, a::NOTE, &i18n::tr!(ta::FAILED, error));
            }
        }
        d.line = line;
        d.update(root);
    }
}
