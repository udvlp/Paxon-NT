//! File › Remote access: the address at which other computers reach the core (from its next
//! start, `general.listen`), the relay it is reached through from outside (`general.relay`,
//! the user's consent; the core follows it at once) and the keys of the clients it lets in,
//! made and taken back through the core ([`Command::AddClient`], [`Command::RemoveClient`])
//! by the window on the core's own computer.

use paxcore::{Command, RelayInfo, RemoteClient, RequestId};
use widgets::Control;
use widgets::input::Event;
use widgets::lists::{Row, selected_row};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use i18n::form::remote_access as t;
use paxon::forms::remote_access::id;

use super::App;
use super::dialogs::Dialog;
use super::ui;
use crate::Forms;

/// The open dialog: the clients as the core last told them, and why the keys cannot be
/// managed from here (None: they can).
struct RemoteDialog {
    clients: Vec<RemoteClient>,
    cannot: Option<i18n::Id>,
    /// A core in a process of its own: it has the relay link.
    separate: bool,
    /// How the core's relay link stands, as told.
    relay: String,
}

/// The relay offered when the user turns it on.
const DEFAULT_RELAY: &str = "wss://relay.paxon.app";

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
    /// The client selected in the list.
    fn selected(&self, root: &Control) -> Option<&RemoteClient> {
        let i = root.find(id::CLIENTS).and_then(|lv| selected_row(&lv.list))?;
        self.clients.get(i)
    }

    /// The buttons for the keys only when there is something to do.
    fn update(&self, root: &mut Control) {
        let can = self.cannot.is_none();
        let name = !ui::text(root, id::NAME).trim().is_empty();
        let selected = self.selected(root).is_some();
        for c in [id::CLIENTS_LABEL, id::CLIENTS, id::NAME_LABEL, id::NAME, id::KEY_LABEL, id::KEY]
        {
            ui::set_enabled(root, c, can);
        }
        ui::set_enabled(root, id::ADD, can && name);
        ui::set_enabled(root, id::REMOVE, can && selected);
        let on = ui::checked(root, id::RELAY);
        ui::set_enabled(root, id::RELAY, self.separate);
        ui::set_enabled(root, id::RELAY_URL, self.separate && on);
        let readable = relay_of(root).is_some();
        let state = if readable { self.relay.as_str() } else { t::BAD_RELAY.text() };
        ui::set_caption(root, id::RELAY_STATE, state);
        ui::set_enabled(root, id::OK, readable);
    }
}

impl Dialog for RemoteDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Click(n) if n == id::ADD && self.cannot.is_none() => {
                let name = ui::text(cx.root(), id::NAME).trim().to_string();
                if !name.is_empty() {
                    let request = app.new_request();
                    app.core.send(Command::AddClient { request, name });
                }
            }
            // turned on: the relay offered if none is typed
            Event::Click(n) if n == id::RELAY => {
                let root = cx.root();
                if ui::checked(root, id::RELAY) && ui::text(root, id::RELAY_URL).trim().is_empty() {
                    ui::set_text(root, id::RELAY_URL, DEFAULT_RELAY);
                }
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
        if result != DialogResult::Ok {
            return;
        }
        let listen = ui::text(root, id::LISTEN).trim().to_string();
        let relay = relay_of(root).unwrap_or_else(|| app.config.general.relay.clone());
        let g = &mut app.config.general;
        if g.listen != listen || g.relay != relay {
            g.listen = listen;
            g.relay = relay;
            app.persist();
        }
    }
}

impl App {
    /// File › Remote access.
    pub(super) fn open_remote_access(&mut self, forms: &Forms, cx: &mut Context) {
        let mut d = match forms.live_form(id::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => return paxon::log::error(format_args!("{}: {e}", id::FORM)),
        };
        ui::set_text(&mut d, id::LISTEN, &self.config.general.listen);
        ui::set_checked(&mut d, id::RELAY, !self.config.general.relay.is_empty());
        ui::set_text(&mut d, id::RELAY_URL, &self.config.general.relay);
        // keys only for a core of its own on this computer
        let cannot = match self.core.link_state() {
            None => Some(t::NOT_SEPARATE),
            Some(l) if !l.local => Some(t::NOT_HERE),
            Some(_) => None,
        };
        if let Some(why) = cannot {
            ui::set_caption(&mut d, id::NOTE, why.text());
        }
        let separate = self.core.separate();
        let dialog = RemoteDialog { clients: Vec::new(), cannot, separate, relay: String::new() };
        dialog.update(&mut d);
        self.dialogs.show_modal(cx, d, dialog);
        if separate {
            let request = self.new_request();
            self.core.send(Command::ListClients { request });
        }
    }

    /// The core has told the clients' keys (answering this window: the dialog asked).
    pub(super) fn clients_told(
        &mut self,
        cx: &mut Context,
        _: RequestId,
        clients: Vec<RemoteClient>,
        key: Option<String>,
        error: String,
        relay: Option<RelayInfo>,
    ) {
        let Some((form, d)) = self.dialogs.find_mut::<RemoteDialog>() else { return };
        let Some(root) = cx.get(form) else { return };
        if let Some(lv) = root.find_mut(id::CLIENTS) {
            lv.list.rows =
                clients.iter().map(|c| Row::new([c.name.as_str(), c.created.as_str()])).collect();
        }
        d.clients = clients;
        d.relay = relay.as_ref().map(relay_text).unwrap_or_default();
        if let Some(key) = key {
            ui::set_text(root, id::KEY, &key);
            ui::set_text(root, id::NAME, "");
        }
        if !error.is_empty() {
            ui::set_caption(root, id::NOTE, &i18n::tr!(t::KEYS_FAILED, &error));
        } else {
            ui::set_caption(root, id::NOTE, t::NOTE.text());
        }
        d.update(root);
    }
}
