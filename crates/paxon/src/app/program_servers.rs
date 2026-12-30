//! The pages KISS server and AGWPE server of Reachable from other computers (`remote_dlg`):
//! the servers of the core over which other programs use its radio channels
//! (`config::Programs`), and how they stand, which the core is asked for while the dialog is
//! open ([`Command::ProgramServers`]).

use portable::time::{Duration, Instant};

use config::{ProgramServer, Programs};
use paxcore::{Command, ConnectedProgram, CoreLink, ProgramServerState, RadioId, RequestId};
use widgets::Control;
use widgets::lists::Row;
use widgets::window::Context;

use crate::controls;
use crate::forms::remote_access::id::{self, ServerIds};
use i18n::form::remote_access as t;

use super::App;
use super::core_switcher::plain;
use super::remote_dlg::RemoteDialog;
use super::ui;
use portable::Every as Ticker;

/// How often the event loop looks whether to ask.
const TICK: Duration = Duration::from_secs(1);
/// The core is asked again so long after its answer.
const AGAIN: Duration = Duration::from_secs(2);
/// A question without an answer is asked again.
const ANSWER: Duration = Duration::from_secs(30);
/// Of the programs connected as many are named, the others counted.
const NAMED: usize = 3;

/// The two pages of the open dialog.
pub(super) struct ServerPages {
    /// The settings as the dialog has found or applied them.
    saved: Programs,
    /// The radio channels offered: what the settings name them by, and their names.
    radios: Vec<(String, String)>,
    /// The core has these servers.
    known: bool,
    /// How they stand (KISS, AGWPE), as last told.
    states: Option<(ProgramServerState, ProgramServerState)>,
    asked: Option<(RequestId, Instant)>,
    next: Instant,
    _ticker: Option<Ticker>,
}

/// The port typed on a page.
fn port_of(root: &Control, ids: &ServerIds) -> Option<u32> {
    let port = ui::text(root, ids.port).trim().parse().ok()?;
    (1..=65535).contains(&port).then_some(port)
}

/// The addresses typed on a page.
fn allowed_of(root: &Control, ids: &ServerIds) -> Vec<String> {
    let typed = ui::text(root, ids.allowed);
    let parts = typed.split([',', ';', ' ']).map(str::trim);
    parts.filter(|a| !a.is_empty()).map(str::to_string).collect()
}

impl ServerPages {
    /// The settings on the page `ids`. A port that cannot be read stays as it was; it
    /// matters only while the server is on ([`Self::usable`]).
    fn server(&self, root: &Control, ids: &ServerIds, saved: &ProgramServer) -> ProgramServer {
        let radio = controls::selected(root, ids.radio).unwrap_or(0);
        // (the first entry: all)
        let radio = radio.checked_sub(1).and_then(|i| self.radios.get(i));
        ProgramServer {
            on: ui::checked(root, ids.on),
            port: port_of(root, ids).unwrap_or(saved.port),
            network: ui::checked(root, ids.network),
            allowed: allowed_of(root, ids),
            radio: radio.map(|(id, _)| id.clone()).unwrap_or_default(),
            sent: ui::checked(root, ids.sent),
        }
    }

    fn servers(&self, root: &Control) -> Programs {
        Programs {
            kiss: self.server(root, &id::KISS, &self.saved.kiss),
            agwpe: self.server(root, &id::AGWPE, &self.saved.agwpe),
        }
    }

    /// What on the page cannot be used; None: nothing.
    fn wrong(&self, root: &Control, ids: &ServerIds) -> Option<String> {
        if !ui::checked(root, ids.on) {
            return None;
        }
        let Some(port) = port_of(root, ids) else {
            return Some(t::PROGRAMS_BAD_PORT.text().into());
        };
        let other = if ids.page == id::KISS.page { &id::AGWPE } else { &id::KISS };
        let same = ui::checked(root, other.on) && port_of(root, other) == Some(port);
        if same {
            return Some(t::PROGRAMS_SAME_PORT.text().into());
        }
        let server = self.server(root, ids, &ProgramServer::default());
        let bad = server.bad_address().filter(|_| server.network);
        bad.map(|a| i18n::tr!(t::PROGRAMS_BAD_ADDRESS, a))
    }

    /// Whether the dialog `root` can be applied, as far as the servers go.
    pub(super) fn usable(&self, root: &Control) -> bool {
        !self.known || [id::KISS, id::AGWPE].iter().all(|i| self.wrong(root, i).is_none())
    }

    /// The pages follow what is chosen on them and what the core has told.
    pub(super) fn update(&self, root: &mut Control) {
        let now = self.servers(root);
        let told = self.states.as_ref();
        for (ids, now, saved, told) in [
            (&id::KISS, &now.kiss, &self.saved.kiss, told.map(|s| &s.0)),
            (&id::AGWPE, &now.agwpe, &self.saved.agwpe, told.map(|s| &s.1)),
        ] {
            ui::set_enabled(root, ids.on, self.known);
            let on = self.known && now.on;
            for c in [
                ids.here,
                ids.network,
                ids.risk,
                ids.port_label,
                ids.port,
                ids.radio_label,
                ids.radio,
                ids.sent,
                ids.numbers_label,
                ids.numbers,
            ] {
                ui::set_enabled(root, c, on);
            }
            for c in [ids.allowed_label, ids.allowed] {
                ui::set_enabled(root, c, on && now.network);
            }
            let state = if !self.known {
                t::PROGRAMS_OLD.text().to_string()
            } else if let Some(wrong) = self.wrong(root, ids) {
                wrong
            } else if now != saved {
                t::REACH_PENDING.text().to_string()
            } else {
                told.filter(|_| now.on).map(|s| state_text(s, now.port)).unwrap_or_default()
            };
            ui::set_caption(root, ids.state, &state);
            let names = self.numbered(now, saved, told);
            if let Some(lv) = root.find_list_mut(ids.numbers) {
                let first = if ids.page == id::AGWPE.page { 1 } else { 0 };
                let row = |(i, name): (usize, &String)| {
                    Row::new([(first + i).to_string().as_str(), name.as_str()])
                };
                lv.rows = names.iter().enumerate().map(row).collect();
            }
        }
    }

    /// The names of the channels a program gets, in the order of their numbers: as the core
    /// has told, else as chosen.
    fn numbered(
        &self,
        now: &ProgramServer,
        saved: &ProgramServer,
        told: Option<&ProgramServerState>,
    ) -> Vec<String> {
        if let Some(told) = told.filter(|_| now.radio == saved.radio) {
            return told.radios.clone();
        }
        let chosen = |r: &&(String, String)| now.radio.is_empty() || r.0 == now.radio;
        self.radios.iter().filter(chosen).map(|r| r.1.clone()).collect()
    }

    /// The settings of the dialog `root` go into `programs`; whether they are others.
    pub(super) fn apply(&mut self, root: &Control, programs: &mut Programs) -> bool {
        let new = self.servers(root);
        if !self.known || new == self.saved {
            return false;
        }
        (self.saved, *programs) = (new.clone(), new);
        true
    }

    /// Asks the core now how the servers stand; an answer still to come is of before.
    pub(super) fn ask(&mut self, request: RequestId, core: &dyn CoreLink) {
        if self.known {
            self.asked = Some((request, Instant::now()));
            core.send(Command::ProgramServers { request });
        }
    }
}

/// How a server that is switched on stands.
fn state_text(s: &ProgramServerState, port: u32) -> String {
    use i18n::tr;
    if s.device_port {
        return tr!(t::PROGRAMS_DEVICE, port);
    }
    if !s.listening {
        // (nothing yet: the core has not come to it)
        let failed = !s.error.is_empty();
        return if failed { tr!(t::PROGRAMS_FAILED, &s.error) } else { String::new() };
    }
    if s.programs.is_empty() {
        return tr!(t::PROGRAMS_RUNNING, &s.listen);
    }
    let mut names: Vec<String> = s.programs.iter().take(NAMED).map(program_text).collect();
    if s.programs.len() > NAMED {
        names.push(format!("+{}", s.programs.len() - NAMED));
    }
    tr!(t::PROGRAMS_CONNECTED, &s.listen, names.join(", "))
}

/// "127.0.0.1:50123 (DL1ABC-7 > DB0ABC)"; of several connections the first one, the others
/// counted.
fn program_text(p: &ConnectedProgram) -> String {
    match &p.links[..] {
        [] => p.address.clone(),
        [one] => format!("{} ({one})", p.address),
        [first, more @ ..] => format!("{} ({first}, +{})", p.address, more.len()),
    }
}

impl App {
    /// The pages of the dialog `d` as the settings have them; `remote`: the name of the other
    /// computer whose core the window works with.
    pub(super) fn server_pages(&self, d: &mut Control, remote: Option<&str>) -> ServerPages {
        let saved = self.config.programs.clone();
        let mut radios: Vec<(String, String)> = Vec::new();
        for c in self.air_channels() {
            let info = self.model.ports.states.get(&c.port).and_then(|s| s.info.as_ref());
            let id = info.filter(|_| c.radio.is_none()).map(|i| i.node_id());
            let chosen = |s: &ProgramServer| Some(&s.radio) == id.as_ref();
            // (one lent stays only where it is chosen: the core gives it to no program)
            if self.is_lent(c.port) && !chosen(&saved.kiss) && !chosen(&saved.agwpe) {
                continue;
            }
            match c.radio {
                None => radios.extend(id.map(|id| (id, c.name))),
                // (no AX.25 there)
                Some(RadioId::PACTOR) => {}
                Some(_) => radios.push((c.id, c.name)),
            }
        }
        for (ids, s) in [(&id::KISS, &saved.kiss), (&id::AGWPE, &saved.agwpe)] {
            // (its device is gone or switched off)
            if !s.radio.is_empty() && !radios.iter().any(|r| r.0 == s.radio) {
                radios.push((s.radio.clone(), s.radio.clone()));
            }
            if let Some(name) = remote {
                let name = plain(name);
                ui::set_caption(d, ids.here, &i18n::tr!(t::PROGRAMS_HERE_AT, &name));
            }
        }
        if let Some(name) = remote {
            let intro = i18n::tr!(t::KISS_INTRO_AT, &plain(name));
            ui::set_caption(d, id::KISS.intro, &intro);
        }
        let mut names = vec![i18n::form::beacon::ALL_CHANNELS.text().to_string()];
        names.extend(radios.iter().map(|r| r.1.clone()));
        for (ids, s) in [(&id::KISS, &saved.kiss), (&id::AGWPE, &saved.agwpe)] {
            ui::set_checked(d, ids.on, s.on);
            ui::set_checked(d, ids.here, !s.network);
            ui::set_checked(d, ids.network, s.network);
            ui::set_text(d, ids.allowed, &s.allowed.join(", "));
            ui::set_text(d, ids.port, &s.port.to_string());
            ui::set_checked(d, ids.sent, s.sent);
            let place = radios.iter().position(|r| r.0 == s.radio).map_or(0, |i| i + 1);
            controls::set_items(d, ids.radio, &names, Some(place));
        }
        let known = self.core.serves_programs();
        let wake = self.wake.clone();
        ServerPages {
            saved,
            radios,
            known,
            states: None,
            asked: None,
            next: Instant::now(),
            _ticker: known.then(|| Ticker::start("programs", TICK, move || wake())).flatten(),
        }
    }

    /// At each wake of the event loop while the dialog is open: asks the core when it is time.
    pub(super) fn program_servers_wake(&mut self) {
        let Some((_, d)) = self.dialogs.find_mut::<RemoteDialog>() else { return };
        let (p, now) = (&d.programs, Instant::now());
        if p.asked.map_or(now >= p.next, |(_, at)| now >= at + ANSWER) {
            self.ask_program_servers();
        }
    }

    /// The connection to the core is new: no answer comes to what was asked before.
    pub(super) fn program_servers_lost(&mut self) {
        if let Some((_, d)) = self.dialogs.find_mut::<RemoteDialog>() {
            (d.programs.asked, d.programs.next) = (None, Instant::now());
        }
    }

    pub(super) fn ask_program_servers(&mut self) {
        let request = self.new_request();
        if let Some((_, d)) = self.dialogs.find_mut::<RemoteDialog>() {
            d.programs.ask(request, &*self.core);
        }
    }

    /// The core's answer.
    pub(super) fn program_servers_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        kiss: ProgramServerState,
        agwpe: ProgramServerState,
    ) {
        let Some((form, d)) = self.dialogs.find_mut::<RemoteDialog>() else { return };
        let p = &mut d.programs;
        if p.asked.is_none_or(|(r, _)| r != request) {
            return;
        }
        (p.asked, p.next) = (None, Instant::now() + AGAIN);
        let states = Some((kiss, agwpe));
        if p.states != states
            && let Some(root) = cx.get(form)
        {
            p.states = states;
            p.update(root);
        }
    }

    /// Channels have got other names (`renamed`: before and now): the servers stay on them.
    pub(super) fn program_servers_follow(&mut self, renamed: &[(String, String)]) {
        let Programs { kiss, agwpe } = &mut self.config.programs;
        for s in [kiss, agwpe] {
            if let Some((_, new)) = renamed.iter().find(|(old, _)| *old == s.radio) {
                s.radio = new.clone();
            }
        }
    }
}
