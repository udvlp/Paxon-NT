//! The core switcher, Reachable from other computers: whether other computers reach the core
//! in the local network (`general.listen`; the address itself under More; the core listens
//! there at once and tells how others reach it, [`Reach`]), the relay it is reached through
//! from outside (`general.relay`, the user's consent; the core follows it at once; another
//! relay under More) and the computers it lets in, with when they connected last: allowed in
//! a window of its own that shows the new computer's access line as a QR code and as text
//! ([`Command::AddClient`]), and blocked ([`Command::RemoveClient`]), by the window on the
//! core's own computer. Running without a window: the core in the
//! background after the window (`general.core_keep_running`), more windows on it
//! (`general.more_windows`), the core as a service (`core_service.rs`) and stopped.

use paxcore::{Command, Reach, RelayInfo, RemoteClient, RequestId};
use widgets::Control;
use widgets::input::Event;
use widgets::lists::{Row, selected_row};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use crate::forms::remote_access::id;
use i18n::form::remote_access as t;

use super::App;
use super::dialogs::Dialog;
use super::ui;
use crate::Forms;

/// The open dialog: the clients as the core last told them, and why the keys cannot be
/// managed from here (None: they can).
struct RemoteDialog {
    clients: Vec<RemoteClient>,
    cannot: Option<i18n::Id>,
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
}

/// Allow a computer: its name, then its access line (closes with Close).
struct AllowDialog {
    /// The computers allowed so far (a name given again replaces its key).
    names: Vec<String>,
    /// The name the core was asked to allow, until it answers.
    adding: Option<String>,
    /// The access line of the computer just allowed.
    line: Option<String>,
}

impl AllowDialog {
    fn update(&self, root: &mut Control) {
        use crate::forms::allow_client::id as a;
        let name = ui::text(root, a::NAME).trim().to_string();
        ui::set_enabled(root, a::ALLOW, !name.is_empty() && self.adding.is_none());
        ui::set_enabled(root, a::COPY, self.line.is_some());
        ui::set_enabled(root, a::LINE, self.line.is_some());
    }
}

impl Dialog for AllowDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        use crate::forms::allow_client::id as a;
        use i18n::form::allow_client as ta;
        match event {
            Event::Click(n) if n == a::ALLOW && self.adding.is_none() => {
                let name = ui::text(cx.root(), a::NAME).trim().to_string();
                if !name.is_empty() {
                    let request = app.new_request();
                    self.adding = Some(name.clone());
                    app.core.send(Command::AddClient { request, name });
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
fn qr_picture(qr: &paxon_core::access::Qr) -> widgets::glyph::Glyph {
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
    let listen = paxon_core::server::listen_address(listen);
    (listen.is_empty() || listen == paxon_core::server::listen_address(ALL_NETWORKS))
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
        .and_then(|url| paxon_core::relay::parse_url(&url).ok())
        .is_some_and(|u| u.host.eq_ignore_ascii_case(PUBLIC_RELAY_HOST))
}

/// The relay as the dialog `root` has it: None if the address does not read.
fn relay_of(root: &Control) -> Option<String> {
    if !ui::checked(root, id::RELAY) {
        return Some(String::new());
    }
    let url = ui::text(root, id::RELAY_URL).trim().to_string();
    paxon_core::relay::parse_url(&url).is_ok().then_some(url)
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
        use paxon_core::server::listen_address;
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
    fn update(&self, root: &mut Control) {
        let can = self.cannot.is_none();
        let selected = self.selected(root).is_some();
        for c in [id::CLIENTS_LABEL, id::CLIENTS, id::ALLOW] {
            ui::set_enabled(root, c, can);
        }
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
        ui::set_enabled(root, id::OK, readable);
        ui::set_enabled(root, id::APPLY, readable);
    }
}

/// The settings of the dialog `root` into the program's and the core's.
fn apply(app: &mut App, root: &Control) {
    let listen = listen_of(root);
    let relay = relay_of(root).unwrap_or_else(|| app.config.general.relay.clone());
    let keep_running = ui::checked(root, id::KEEP_RUNNING);
    let more_windows = ui::checked(root, id::MORE_WINDOWS);
    let g = &mut app.config.general;
    let new = (listen, relay, keep_running, more_windows);
    if (&g.listen, &g.relay, g.core_keep_running, g.more_windows) != (&new.0, &new.1, new.2, new.3)
    {
        (g.listen, g.relay, g.core_keep_running, g.more_windows) = new;
        app.persist();
    }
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
            // applied at once, and how the core is reached then asked for
            Event::Click(n) if n == id::APPLY && relay_of(cx.root()).is_some() => {
                apply(app, cx.root());
                let request = app.new_request();
                app.core.send(Command::ListClients { request });
            }
            Event::Click(n) if n == id::SERVICE => app.ask_core_service(forms, cx),
            // the windows close when the core has ended (`core_ended`)
            Event::Click(n) if n == id::STOP => {
                let sent = app.core.send(Command::Shutdown { keep_links: true });
                app.change_sent(sent);
            }
            Event::Click(n) if n == id::REMOVE && self.cannot.is_none() => {
                if let Some(c) = self.selected(cx.root()) {
                    let request = app.new_request();
                    app.core.send(Command::RemoveClient { request, name: c.name.clone() });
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
        _: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        if result == DialogResult::Ok {
            apply(app, root);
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
        ui::set_checked(&mut d, id::KEEP_RUNNING, self.config.general.core_keep_running);
        ui::set_checked(&mut d, id::MORE_WINDOWS, self.config.general.more_windows);
        // the service for the core of this computer, stopped only when there is one
        let link = self.core.link_state();
        ui::set_enabled(&mut d, id::SERVICE, link.as_ref().is_none_or(|l| l.local));
        ui::set_enabled(&mut d, id::STOP, link.is_some());
        // keys only for the core on this computer
        let elsewhere = self.core.link_state().is_some_and(|l| !l.local);
        let cannot = elsewhere.then_some(t::NOT_HERE);
        if cannot.is_some() {
            let name = self.remote_core_name().unwrap_or_default();
            ui::set_caption(&mut d, id::NOTE, &i18n::tr!(t::NOT_HERE, &name));
        }
        let dialog = RemoteDialog {
            clients: Vec::new(),
            cannot,
            relay: String::new(),
            relay_info: None,
            reach: None,
            told: false,
            started: listen,
            more,
        };
        dialog.update(&mut d);
        self.dialogs.show_modal(cx, d, dialog);
        let request = self.new_request();
        self.core.send(Command::ListClients { request });
    }

    /// The core has told the clients' keys (answering this window: the dialog asked).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn clients_told(
        &mut self,
        cx: &mut Context,
        _: RequestId,
        clients: Vec<RemoteClient>,
        key: Option<String>,
        error: String,
        relay: Option<RelayInfo>,
        reach: Option<Reach>,
    ) {
        let adding = self.dialogs.find_mut::<AllowDialog>().and_then(|(_, a)| a.adding.take());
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
        let line = key.as_deref().and_then(paxon_core::access::Key::from_text).and_then(|k| {
            let name = adding.clone()?;
            let relay = d.relay_info.as_ref().filter(|r| !r.url.is_empty()).and_then(|r| {
                let core = r.core_id.parse().ok()?;
                Some((r.url.clone(), core))
            });
            let key = k.to_text().replace('-', "");
            Some(paxon_core::access::Access { name, key, relay, address: None }.to_line())
        });
        // a failed change: said in the window that asked for it
        let note = if error.is_empty() || adding.is_some() {
            t::NOTE.text().to_string()
        } else {
            i18n::tr!(t::KEYS_FAILED, &error)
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
                if let Some(code) = paxon_core::access::Qr::of(line)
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
