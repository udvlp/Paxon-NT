//! The loop of the server ([`Hub`]): it passes the commands of the clients to the core and the
//! core's events to the clients they are for.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::{
    ChannelNo, Command, CoreLink, Event, LoanCommand, LoanEvent, PortId, RequestId, Subscription,
};
use paxon_base::log;
use paxon_link::clients::{Clients as KeyFile, Keys, LOCAL, same_name};
use paxon_link::transport::Transport;
use proto::{Hello, ToClient};

use super::listen::{self, listen};
use super::port_log::PortLog;
use super::settings::{SettingsFile, write_last};
use super::{Alone, Client, Ended, KEPT, Msg, Pulse, RelayInfoFn, Server, Times};
use crate::network::{Network, Spawn};
use crate::push::Push;

/// How long a core that ends waits for its writers to send the last events: the program ends
/// after it, and its threads with it.
const LAST_EVENTS: Duration = Duration::from_secs(1);
/// How often the server looks whether the way the core runs has changed (its relay, its
/// address for other computers, the setting that keeps it running): a change of the clients
/// is told at once.
const LOOK: Duration = Duration::from_secs(5);

/// How the core runs ([`Event::CoreState`]), as the clients were told it.
#[derive(PartialEq)]
struct State {
    run: paxcore::CoreRun,
    clients: usize,
    reach: paxcore::Reach,
    relay: Option<paxcore::RelayInfo>,
}

impl State {
    /// The event that tells it, the core up for `up`.
    fn event(&self, up: Duration) -> Event {
        Event::CoreState {
            run: self.run,
            up: up.as_secs(),
            clients: u32::try_from(self.clients).unwrap_or(u32::MAX),
            reach: Some(self.reach.clone()),
            relay: self.relay.clone(),
        }
    }
}

/// The events kept for clients that come back: those to all clients, with their `seq`.
#[derive(Default)]
pub(super) struct Kept {
    events: VecDeque<(u64, Event)>,
    /// The highest `seq` no longer kept.
    gone: u64,
}

impl Kept {
    pub(super) fn push(&mut self, seq: u64, e: &Event) {
        if self.events.len() == KEPT
            && let Some((s, _)) = self.events.pop_front()
        {
            self.gone = s;
        }
        self.events.push_back((seq, e.clone()));
    }

    /// The events after `after`, if none of them has gone.
    pub(super) fn since(&self, after: u64) -> Option<impl Iterator<Item = &(u64, Event)>> {
        (after >= self.gone).then(|| self.events.iter().filter(move |(s, _)| *s > after))
    }
}

/// A number for this run of the core: clients that come back resume only in the same run.
fn new_run() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or_default();
    (nanos ^ (u64::from(std::process::id()) << 32)) & ((1 << 53) - 1)
}

/// The clients connected and what they are told.
#[derive(Default)]
pub(super) struct Clients {
    pub(super) all: BTreeMap<u64, Client>,
    /// The server's request ids: the client and its own id.
    asked: HashMap<RequestId, (u64, RequestId)>,
    next_request: u32,
    seq: u64,
    kept: Kept,
}

impl Clients {
    /// The server's id for the request `theirs` of the client `id`.
    pub(super) fn ask(&mut self, id: u64, theirs: RequestId) -> RequestId {
        self.next_request = self.next_request.wrapping_add(1);
        self.asked.insert(RequestId(self.next_request), (id, theirs));
        RequestId(self.next_request)
    }

    /// The windows and apps connected: all but the commands of the command line
    /// ([`paxcore::knows::TOOL`]), for which the core does nothing it would not do alone.
    fn windows(&self) -> usize {
        self.all.values().filter(|c| !c.tool).count()
    }

    /// The command of the command line that asked `request`, if it was one.
    fn tool_asking(&self, request: RequestId) -> Option<u64> {
        let (id, _) = self.asked.get(&request)?;
        self.all.get(id).filter(|c| c.tool).map(|_| *id)
    }

    /// The client `id` goes: its queue is full.
    fn drop_slow(&mut self, id: u64) {
        if let Some(c) = self.all.remove(&id) {
            log::info(format_args!("client \"{}\" dropped: it does not keep up", c.name));
            c.closer.shutdown(Shutdown::Both);
        }
    }

    /// Gives `e` to the client `id` alone.
    pub(super) fn tell_one(&mut self, e: Event, id: u64) {
        self.seq += 1;
        let m = ToClient::Event { seq: self.seq, event: e };
        if self.all.get(&id).is_some_and(|c| c.out.try_send(m).is_err()) {
            self.drop_slow(id);
        }
    }

    /// Gives `e` to every client but `id`; a client that does not keep up is dropped.
    pub(super) fn tell_others(&mut self, e: Event, id: u64) {
        self.seq += 1;
        self.kept.push(self.seq, &e);
        let mut slow = Vec::new();
        for (&other, c) in self.all.iter().filter(|(other, c)| **other != id && c.live) {
            if c.out.try_send(ToClient::Event { seq: self.seq, event: e.clone() }).is_err() {
                slow.push(other);
            }
        }
        for other in slow {
            self.drop_slow(other);
        }
    }

    /// Gives `e` to the clients it is for; a client that does not keep up is dropped.
    pub(super) fn pass_on(&mut self, mut e: Event) {
        self.seq += 1;
        let only = match e.request_mut() {
            Some(r) => match self.asked.remove(r) {
                Some((client, theirs)) => {
                    *r = theirs;
                    Some(client)
                }
                // asked by a client that has gone
                None => return,
            },
            None => None,
        };
        // kept for clients that come back: what goes to all
        if only.is_none() {
            self.kept.push(self.seq, &e);
        }
        let mut slow = Vec::new();
        for (id, c) in &self.all {
            // (the end goes to all)
            let waits = !c.live && !matches!(e, Event::Stopped { .. });
            if only.is_some_and(|o| o != *id)
                || (only.is_none() && waits)
                || !c.subscription.wants(&e)
            {
                continue;
            }
            if c.out.try_send(ToClient::Event { seq: self.seq, event: e.clone() }).is_err() {
                slow.push(*id);
            }
        }
        for id in slow {
            self.drop_slow(id);
        }
    }

    /// The client `id` has come back: what it has missed after `after`, if it is all still
    /// there (`same_run`: it was connected to this run of the core).
    fn resume(&mut self, id: u64, after: u64, same_run: bool) {
        let Some(c) = self.all.get_mut(&id) else { return };
        c.live = true;
        let since = self.kept.since(after).filter(|_| same_run);
        let complete = since.is_some();
        let mut full = false;
        for (s, e) in since.into_iter().flatten() {
            if c.subscription.wants(e) {
                full |= c.out.try_send(ToClient::Event { seq: *s, event: e.clone() }).is_err();
            }
        }
        let m = ToClient::Event { seq: self.seq, event: Event::Resumed { complete } };
        full |= c.out.try_send(m).is_err();
        log::info(format_args!(
            "client \"{}\" resumed after {after}{}",
            c.name,
            if complete { "" } else { ": not all kept" }
        ));
        if full {
            self.drop_slow(id);
        }
    }
}

impl Client {
    /// For the log: its key and address; a script or an AI agent with what it calls itself.
    fn told(&self) -> String {
        if self.api {
            format!("\"{}\" ({:?})", self.name, self.computer)
        } else {
            format!("\"{}\"", self.name)
        }
    }

    /// Whether the key it came with is still one of `keys` (the local key is none of them).
    fn has_key(&self, keys: &KeyFile) -> bool {
        self.key == LOCAL || keys.key(&self.key).as_ref() == Some(&self.used)
    }
}

/// How the loop ends.
pub(super) enum End {
    /// The core has ended by itself.
    Stopped,
    /// The core is to end.
    Shutdown { keep_links: bool },
}

/// Whether the loop goes on.
type Flow = ControlFlow<End>;

/// The server while it runs: the core and its clients.
pub(super) struct Hub {
    pub(super) core: Box<dyn CoreLink>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    keys: Keys,
    hello: Hello,
    times: Times,
    alone: Option<Alone>,
    pub(super) settings: SettingsFile,
    report: Option<String>,
    /// The file of the clients' keys.
    keys_file: Option<PathBuf>,
    relay: Option<RelayInfoFn>,
    attended: Arc<AtomicBool>,
    pulse: Pulse,
    push: Option<Push>,
    pub(super) network: Network,
    /// Serves a listener in a thread of its own.
    pub(super) spawn: Spawn,
    /// The core's own listener, and what tells the listeners to end.
    addr: Option<SocketAddr>,
    stopping: Arc<AtomicBool>,
    /// The number of the last connection.
    ids: Arc<AtomicU64>,
    /// The thread for the commands about files.
    files: Option<Sender<(u64, Command)>>,
    pub(super) clients: Clients,
    pub(super) device_numbers: Option<Vec<Option<PortId>>>,
    pub(super) port_log: PortLog,
    /// This run of the core.
    run: u64,
    /// The channels each client keeps for its connect dialog: given free when it goes.
    reserved: HashMap<u64, BTreeSet<ChannelNo>>,
    /// The channels of the connections the commands of the command line have set up, and which
    /// one: they end with it.
    tool_channels: HashMap<ChannelNo, u64>,
    /// The loans of the lent ports, and the client that has each.
    loans: HashMap<u32, u64>,
    /// Since when the core has had no client, and how long it waits then.
    empty: Option<(Instant, Option<Duration>)>,
    /// Whether the core comes back: its clients connect again.
    restart: bool,
    /// A client asked it to go on running once it is alone ([`Command::KeepRunning`]).
    keep_once: bool,
    started: Instant,
    /// How the core runs, as the clients were told it last, and when to look again.
    told: Option<State>,
    look: Instant,
    /// When to look at the file of the clients' keys again.
    look_at_keys: Instant,
    /// The clients let go for their key that have not ended yet: what they send no longer
    /// counts.
    let_go: BTreeSet<u64>,
}

impl Hub {
    /// Serves the listeners of `server`; its loop is [`Hub::run`].
    pub(super) fn new(server: Server, core: Box<dyn CoreLink>) -> Hub {
        let Server {
            listener,
            tx,
            rx,
            keys,
            hello,
            times,
            alone,
            settings,
            report,
            clients: keys_file,
            attended,
            pulse,
            relay,
            push,
            mut network,
        } = server;
        let addr = listener.local_addr().ok();
        let stopping = Arc::new(AtomicBool::new(false));
        let ids = Arc::new(AtomicU64::new(0));
        // each listener in a thread of its own
        let spawn: Spawn = {
            let (tx, stopping, ids) = (tx.clone(), stopping.clone(), ids.clone());
            let (keys, hello) = (keys.clone(), hello.clone());
            Box::new(move |listener, own| {
                let (tx, stopping, ids) = (tx.clone(), stopping.clone(), ids.clone());
                let (keys, hello) = (keys.clone(), hello.clone());
                thread::spawn(move || {
                    listen(listener, tx, keys, hello, times, [&stopping, &own], &ids)
                });
            })
        };
        spawn(listener, Arc::new(AtomicBool::new(false)));
        network.start(&spawn);
        let files = settings.clone().map(|p| files_thread(p, tx.clone()));
        let empty = Some((Instant::now(), alone.as_ref().map(|a| a.first)));
        Hub {
            core,
            tx,
            rx,
            keys,
            hello,
            times,
            alone,
            settings: SettingsFile::new(settings),
            report,
            keys_file,
            relay,
            attended,
            pulse,
            push,
            network,
            spawn,
            addr,
            stopping,
            ids,
            files,
            clients: Clients::default(),
            device_numbers: None,
            port_log: PortLog::default(),
            run: new_run(),
            reserved: HashMap::new(),
            tool_channels: HashMap::new(),
            loans: HashMap::new(),
            empty,
            restart: false,
            keep_once: false,
            started: Instant::now(),
            told: None,
            look: Instant::now(),
            look_at_keys: Instant::now() + times.keys,
            let_go: BTreeSet::new(),
        }
    }

    /// Passes commands and events on until the core ends.
    pub(super) fn run(mut self) -> Ended {
        let end = loop {
            self.pulse.beat(self.core.last_round());
            self.check_keys();
            let windows = self.clients.windows();
            self.attended.store(windows > 0, Ordering::Relaxed);
            self.tell_state();
            // the last client gone (left or dropped)
            if windows == 0 && self.empty.is_none() {
                self.empty = Some((Instant::now(), self.alone.as_ref().map(|a| a.linger)));
            }
            let flow = match self.wait() {
                ControlFlow::Continue(Some(msg)) => self.take(msg),
                ControlFlow::Continue(None) => Flow::Continue(()),
                ControlFlow::Break(end) => Flow::Break(end),
            };
            if let ControlFlow::Break(end) = flow {
                break end;
            }
        };
        self.finish(end)
    }

    /// Lets the clients go whose key the file no longer has: taken back or made anew by
    /// `paxon-core --remove-client` or `--add-client`, which do not tell the core. Not while
    /// the file cannot be read.
    fn check_keys(&mut self) {
        if Instant::now() < self.look_at_keys {
            return;
        }
        self.look_at_keys = Instant::now() + self.times.keys;
        let Some(Ok(keys)) = self.keys_file.as_deref().map(KeyFile::load) else {
            return;
        };
        let all = &mut self.clients.all;
        for (id, c) in all.extract_if(.., |_, c| !c.has_key(&keys)) {
            log::info(format_args!("client \"{}\" let go: its key has been taken back", c.name));
            c.closer.shutdown(Shutdown::Both);
            self.let_go.insert(id);
        }
        if let Some(p) = &mut self.push {
            p.keep(|name| keys.key(name));
        }
    }

    /// Tells the clients how the core runs when that has changed.
    fn tell_state(&mut self) {
        let clients = self.clients.windows();
        if Instant::now() < self.look && self.told.as_ref().is_some_and(|t| t.clients == clients) {
            return;
        }
        let run = if paxon_system::upgrade::as_service() {
            paxcore::CoreRun::Service
        } else if self.alone.as_ref().is_none_or(|a| self.keep_once || (a.keep)()) {
            paxcore::CoreRun::Background
        } else {
            paxcore::CoreRun::Window
        };
        let now = State {
            run,
            clients,
            reach: self.network.reach(),
            relay: self.relay.as_ref().map(|f| f()).filter(|r| !r.url.is_empty()),
        };
        if self.told.as_ref() != Some(&now) {
            let event = now.event(self.started.elapsed());
            for c in self.clients.all.values() {
                let _ = c.out.try_send(ToClient::Event { seq: 0, event: event.clone() });
            }
            self.told = Some(now);
        }
        self.look = Instant::now() + LOOK;
    }

    /// The next message; None: a time has come that was waited for (the end of a core alone,
    /// another try at the address for other computers, a text for a client that is not
    /// connected, another look at how the core runs or at the keys).
    fn wait(&mut self) -> ControlFlow<End, Option<Msg>> {
        let ending = match (&self.alone, self.empty) {
            (Some(_), Some((since, Some(wait)))) => Some(since + wait),
            _ => None,
        };
        if let Some(p) = &mut self.push {
            p.tick(Instant::now());
        }
        let texts = self.push.as_ref().and_then(Push::due);
        let until = [ending, self.network.again(), texts]
            .into_iter()
            .flatten()
            .fold(self.look.min(self.look_at_keys), Instant::min);
        match self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(m) => ControlFlow::Continue(Some(m)),
            Err(RecvTimeoutError::Timeout) => {
                self.network.retry(&self.spawn);
                if let (Some(a), Some((since, Some(_)))) = (&self.alone, self.empty)
                    && ending.is_some_and(|t| Instant::now() >= t)
                {
                    if std::mem::take(&mut self.keep_once) || (a.keep)() {
                        // asked again only when a client has come and gone
                        self.empty = Some((since, None));
                    } else {
                        log::info("no client: the core ends");
                        return ControlFlow::Break(End::Shutdown { keep_links: true });
                    }
                }
                ControlFlow::Continue(None)
            }
            Err(RecvTimeoutError::Disconnected) => {
                ControlFlow::Break(End::Shutdown { keep_links: true })
            }
        }
    }

    fn take(&mut self, msg: Msg) -> Flow {
        match msg {
            Msg::Wake => return self.events(),
            Msg::Joined { id, client } => self.joined(id, client),
            Msg::Left { id } => self.left(id),
            Msg::Command { id, command } => return self.command(id, command),
            Msg::Answer { id, event } => self.clients.tell_one(event, id),
            Msg::PushGone { token } => {
                if let Some(p) = &mut self.push {
                    p.gone(&token);
                }
            }
            Msg::SettingsChanged { by, change } => self.settings_changed(by, change),
            Msg::UpdateProgram { version, by, reply } => {
                let _ = reply.send(self.update_program(version, by));
            }
            Msg::Adopt { transport, origin } => self.adopt(transport, origin),
            Msg::Stop { keep_links, restart } => {
                self.restart = restart;
                return Flow::Break(End::Shutdown { keep_links });
            }
        }
        Flow::Continue(())
    }

    /// The events of the core, to the clients and as notifications.
    fn events(&mut self) -> Flow {
        let mut ended = false;
        for e in self.core.take_events() {
            ended |= matches!(e, Event::Stopped { .. });
            self.log_port(&e);
            self.note_tool_channel(&e);
            if let Event::Loan { loan, what } = &e {
                let id = self.loans.get(loan).copied();
                if matches!(what, LoanEvent::Ended { .. }) {
                    self.loans.remove(loan);
                }
                if let Some(id) = id {
                    self.clients.tell_one(e, id);
                }
                continue;
            }
            self.note_loan(&e);
            if let Some(p) = &mut self.push {
                let here = |key: &str| self.clients.all.values().any(|c| same_name(&c.key, key));
                p.take(&e, here, Instant::now());
            }
            self.clients.pass_on(e);
        }
        if ended { Flow::Break(End::Stopped) } else { Flow::Continue(()) }
    }

    /// Keeps which channels the commands of the command line are connected on.
    fn note_tool_channel(&mut self, e: &Event) {
        match e {
            Event::ConnectResult { request, channel: Some(channel), result: Ok(()) } => {
                if let Some(id) = self.clients.tool_asking(*request) {
                    self.tool_channels.insert(*channel, id);
                }
            }
            Event::Disconnected { channel, .. } => {
                self.tool_channels.remove(channel);
            }
            _ => {}
        }
    }

    /// Keeps who has a loan; one whose client has gone meanwhile ends.
    fn note_loan(&mut self, e: &Event) {
        if let Event::PortBorrowed { request, loan: Some(loan), .. } = e {
            match self.clients.asked.get(request) {
                Some((id, _)) => {
                    self.loans.insert(*loan, *id);
                }
                None => {
                    self.core.send(Command::Loan { loan: *loan, what: LoanCommand::End });
                }
            }
        }
    }

    /// A command of the command line comes: it asks and goes, which nobody else is told.
    fn tool_joined(&mut self, id: u64, client: Client) {
        let session = Event::Session { run: self.run };
        let state = self.told.as_ref().map(|t| t.event(self.started.elapsed()));
        for event in [Some(session), state].into_iter().flatten() {
            let _ = client.out.try_send(ToClient::Event { seq: 0, event });
        }
        self.clients.all.insert(id, client);
    }

    fn joined(&mut self, id: u64, client: Client) {
        // (its key may have been taken back since the handshake looked it up)
        let keys = self.keys_file.as_deref().filter(|_| client.key != LOCAL).map(KeyFile::load);
        if let Some(Ok(keys)) = keys
            && !client.has_key(&keys)
        {
            log::info(format_args!("client \"{}\" not let in: its key is taken back", client.name));
            client.closer.shutdown(Shutdown::Both);
            self.let_go.insert(id);
            return;
        }
        if client.tool && !client.borrower && !client.api {
            return self.tool_joined(id, client);
        }
        log::info(format_args!("client {} connected", client.told()));
        // when it connected last, for the list of the clients
        if let Some(p) = &self.keys_file
            && client.key != LOCAL
            && let Err(e) = paxon_link::clients::seen(p, &client.key)
        {
            log::error(e);
        }
        if client.borrower || client.api {
            return self.tool_joined(id, client);
        }
        let session = Event::Session { run: self.run };
        let _ = client.out.try_send(ToClient::Event { seq: 0, event: session });
        // every window hears it, not only the first (K-19)
        if let Some(text) = self.report.clone() {
            let _ = client.out.try_send(ToClient::Event { seq: 0, event: Event::Report { text } });
        }
        if let Some(p) = &mut self.push {
            p.connected(&client.key);
        }
        self.clients.all.insert(id, client);
        self.empty = None;
    }

    fn left(&mut self, id: u64) {
        self.let_go.remove(&id);
        if let Some(c) = self.clients.all.remove(&id) {
            if !c.tool || c.borrower || c.api {
                log::info(format_args!("client {} disconnected", c.told()));
            }
            c.closer.shutdown(Shutdown::Both);
        }
        for (channel, _) in self.tool_channels.extract_if(|_, by| *by == id) {
            self.core.send(Command::Disconnect { channel });
        }
        for (loan, _) in self.loans.extract_if(|_, by| *by == id) {
            self.core.send(Command::Loan { loan, what: LoanCommand::End });
        }
        self.clients.asked.retain(|_, (client, _)| *client != id);
        for channel in self.reserved.remove(&id).unwrap_or_default() {
            if !self.core.send(Command::Reserve { channel, reserved: false }) {
                break;
            }
        }
    }

    /// Hands an update request to a window of this computer; whether one has it.
    fn update_program(&self, version: String, by: String) -> bool {
        let event = Event::UpdateProgram { version, by };
        let mut windows = self.clients.all.values();
        windows
            .find(|c| c.key == LOCAL && !c.tool && event.known_by(&c.knows))
            .is_some_and(|c| c.out.try_send(ToClient::Event { seq: 0, event }).is_ok())
    }

    /// Serves a connection that came another way (a relay session).
    fn adopt(&self, transport: Transport, origin: String) {
        let id = self.ids.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, keys, hello) = (self.tx.clone(), self.keys.clone(), self.hello.clone());
        let times = self.times;
        thread::spawn(move || listen::adopted(id, transport, &origin, &tx, &keys, &hello, times));
    }

    fn command(&mut self, id: u64, command: Command) -> Flow {
        if self.let_go.contains(&id) {
            return Flow::Continue(());
        }
        // a command makes its client live; one that comes back is so after its resume
        if !matches!(
            command,
            Command::Subscribe { .. } | Command::Resume { .. } | Command::SetPush { .. }
        ) && let Some(c) = self.clients.all.get_mut(&id)
        {
            c.live = !c.borrower;
        }
        match command {
            Command::SetPush { push: target } => {
                if let (Some(p), Some(c)) = (&mut self.push, self.clients.all.get(&id)) {
                    p.set(&c.key, &c.used, target);
                }
            }
            Command::Resume { run, after } => self.clients.resume(id, after, run == self.run),
            Command::Subscribe { channels, monitor } => {
                if let Some(c) = self.clients.all.get_mut(&id) {
                    c.subscription = Subscription { channels, monitor };
                }
            }
            Command::ListClients { .. }
            | Command::AddClient { .. }
            | Command::RemoveClient { .. } => self.manage_clients(id, &command),
            // files on the core's computer: answered to the asker alone
            Command::Upload { .. } | Command::ListFolder { .. } | Command::Download { .. } => {
                if let Some(files) = &self.files {
                    let _ = files.send((id, command));
                }
            }
            Command::Shutdown { keep_links } => return Flow::Break(End::Shutdown { keep_links }),
            Command::KeepRunning {} => {
                log::info("asked to go on running without clients this time");
                self.keep_once = true;
            }
            Command::CoreSettings { request } => self.core_settings(id, request),
            Command::PutCoreSettings { settings, base } => {
                self.put_core_settings(id, settings, base);
            }
            Command::OtherPorts { request, access } => {
                let tx = self.tx.clone();
                thread::spawn(move || {
                    let (ports, error) = match crate::borrow::lent_ports(&access) {
                        Ok(ports) => (ports, String::new()),
                        Err(e) => (Vec::new(), e),
                    };
                    let event = Event::OtherPorts { request, ports, error };
                    let _ = tx.send(Msg::Answer { id, event });
                });
            }
            Command::ReturnPort { port } => self.return_port(id, &port),
            // (a loan is of the client that has it)
            Command::Loan { loan, .. } if self.loans.get(&loan) != Some(&id) => {}
            Command::BorrowPort { request, port, .. } => {
                let Some(c) = self.clients.all.get(&id) else { return Flow::Continue(()) };
                let by = if c.key == LOCAL { c.computer.clone() } else { c.key.clone() };
                return self.pass_to_core(id, Command::BorrowPort { request, port, by });
            }
            command => return self.pass_to_core(id, command),
        }
        Flow::Continue(())
    }

    /// The keys of the clients: answered to the asker only; a client whose key is taken back
    /// or made anew goes at once (CC-28). The asker itself goes after its answer when it took
    /// back its own key; with a new one it stays as long as its connection does.
    fn manage_clients(&mut self, id: u64, command: &Command) {
        let Some(c) = self.clients.all.get(&id) else { return };
        let (by, own) = (c.name.clone(), c.key.clone());
        let answer = match &self.keys_file {
            Some(p) => paxon_link::clients::manage(p, command),
            None => None,
        };
        let mut answer = answer.unwrap_or_else(|| Event::Clients {
            request: command.clone().request_mut().copied().unwrap_or_default(),
            clients: vec![],
            key: None,
            error: "no keys here".into(),
            relay: None,
            reach: None,
        });
        let clients = &mut self.clients.all;
        if let Event::Clients { relay, reach, clients: listed, .. } = &mut answer {
            *relay = self.relay.as_ref().map(|f| f());
            *reach = Some(self.network.reach());
            for l in listed {
                let window = |c: &Client| !c.tool || c.borrower;
                l.connected = clients.values().any(|c| window(c) && same_name(&c.key, &l.name));
            }
        }
        if let (
            Command::RemoveClient { name, .. } | Command::AddClient { name, .. },
            Event::Clients { error, .. },
        ) = (command, &answer)
            && error.is_empty()
        {
            let done = match command {
                Command::AddClient { .. } => "made",
                _ => "taken back",
            };
            log::info(format_args!("key of client \"{name}\" {done} by \"{by}\""));
            if let Some(p) = &mut self.push {
                p.forget(name);
            }
            // (the asker gets its answer)
            let gone: Vec<u64> = clients
                .iter()
                .filter(|(k, g)| same_name(&g.key, name) && **k != id)
                .map(|(k, _)| *k)
                .collect();
            for k in gone {
                if let Some(g) = clients.remove(&k) {
                    g.closer.shutdown(Shutdown::Both);
                    self.let_go.insert(k);
                }
            }
            // (with its new key it stays)
            if let Event::Clients { key: Some(key), .. } = &answer
                && let Some(c) = clients.get_mut(&id).filter(|c| same_name(&c.key, name))
                && let Some(key) = proto::Key::from_text(key)
            {
                c.used = key;
            }
        }
        let blocked = match (command, &answer) {
            (Command::RemoveClient { name, .. }, Event::Clients { error, .. }) => {
                error.is_empty() && same_name(&own, name)
            }
            _ => false,
        };
        self.clients.tell_one(answer, id);
        if blocked && let Some(c) = self.clients.all.remove(&id) {
            // (its writer sends what is queued and ends with its sender)
            let Client { out, written, closer, .. } = c;
            drop(out);
            thread::spawn(move || {
                let _ = written.recv_timeout(LAST_EVENTS);
                closer.shutdown(Shutdown::Both);
            });
        }
    }

    /// A command for the core itself.
    fn pass_to_core(&mut self, id: u64, mut command: Command) -> Flow {
        self.restore_hidden(id, &mut command);
        self.note(id, &command);
        self.tell_sender(id, &command);
        if let Some(r) = command.request_mut() {
            *r = self.clients.ask(id, *r);
        }
        if self.core.send(command) {
            Flow::Continue(())
        } else {
            Flow::Break(End::Shutdown { keep_links: true })
        }
    }

    /// Keeps what the server needs of a command: the ports of the devices, the channels
    /// reserved.
    fn note(&mut self, id: u64, command: &Command) {
        match command {
            Command::DeviceNumbers { numbers } => self.ports_told(id, numbers),
            // (what the core runs with from now on; the file is written on `PutCoreSettings`)
            Command::Settings { settings: s } => log::info(format_args!(
                "settings of \"{}\" taken: {} channels, {} lines",
                self.clients.all.get(&id).map(|c| c.name.as_str()).unwrap_or_default(),
                s.channels,
                s.console_rows
            )),
            // (what goes on the air by itself can be told from what the user does)
            Command::Connect { path, .. } | Command::Ping { path, .. } => {
                if let Some(c) = self.clients.all.get(&id).filter(|c| c.api) {
                    let what =
                        if matches!(command, Command::Ping { .. }) { "pings" } else { "calls" };
                    log::info(format_args!("client {} {what} {path:?}", c.told()));
                }
            }
            Command::Reserve { channel, reserved: true } => {
                self.reserved.entry(id).or_default().insert(*channel);
            }
            Command::Reserve { channel, reserved: false } => {
                for kept in self.reserved.values_mut() {
                    kept.remove(channel);
                }
            }
            _ => {}
        }
    }

    /// The other windows hear who sent before the echo comes (K-14).
    fn tell_sender(&mut self, id: u64, command: &Command) {
        let channel = match command {
            Command::SendText { channel, .. } => *channel,
            Command::SendTextBlock { channel, .. }
            | Command::SendTextKey { channel, .. }
            | Command::SendCommand { channel, .. } => (*channel).into(),
            _ => return,
        };
        if self.clients.all.len() < 2 {
            return;
        }
        let Some(c) = self.clients.all.get(&id) else { return };
        let by = if c.computer.is_empty() { c.key.clone() } else { c.computer.clone() };
        self.clients.tell_others(Event::SentBy { channel, by }, id);
    }

    /// Ends the core if it still runs; its last events go to the clients, then the listeners
    /// end.
    fn finish(self, end: End) -> Ended {
        // (at once, so that they are not kept: nobody would be there after the start)
        for &channel in self.tool_channels.keys().chain(self.tool_channels.keys()) {
            self.core.send(Command::Disconnect { channel });
        }
        let Hub {
            core,
            mut clients,
            mut network,
            restart,
            stopping,
            addr,
            device_numbers,
            settings,
            rx,
            ..
        } = self;
        let last = match end {
            End::Stopped => Vec::new(),
            End::Shutdown { keep_links } => core.shutdown(keep_links),
        };
        for msg in rx.try_iter() {
            if let (Msg::SettingsChanged { change, .. }, Some(p)) = (msg, settings.path()) {
                write_last(p, change, device_numbers.as_deref());
            }
        }
        let mut events = Vec::new();
        for mut e in last {
            if let Event::Stopped { restart: r } = &mut e {
                *r = restart;
            }
            events.push(e.clone());
            clients.pass_on(e);
        }
        // the writers send what is queued, then end with their senders
        let mut writers = Vec::new();
        for (_, c) in std::mem::take(&mut clients.all) {
            drop(c.out);
            c.closer.shutdown(Shutdown::Read);
            writers.push(c.written);
        }
        stopping.store(true, Ordering::SeqCst);
        network.stop();
        if let Some(a) = addr {
            // wakes the listener to see it should end
            let _ = TcpStream::connect_timeout(&a, Duration::from_secs(1));
        }
        // the program ends next: the clients would not hear of the end otherwise
        let until = Instant::now() + LAST_EVENTS;
        for w in writers {
            let _ = w.recv_timeout(until.saturating_duration_since(Instant::now()));
        }
        Ended { events, device_numbers }
    }
}

/// The commands about files run in a thread of their own, one after the other: a slow disk or a
/// network drive that is gone does not hold the events of all clients (CC-29).
fn files_thread(settings: PathBuf, tx: Sender<Msg>) -> Sender<(u64, Command)> {
    let (files, todo) = mpsc::channel::<(u64, Command)>();
    thread::spawn(move || {
        for (id, command) in todo {
            if let Some(event) = crate::files::answer(&settings, id, &command)
                && tx.send(Msg::Answer { id, event }).is_err()
            {
                break;
            }
        }
    });
    files
}
