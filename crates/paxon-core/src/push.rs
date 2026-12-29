//! Notifications for clients that are not connected (the app on a phone, [`Command::SetPush`]):
//! what happens on the channels, encrypted for the client and handed to the relay
//! ([`crate::relay::core`]), which passes it to the push service of the phone.
//!
//! Each client's key has one registration (`<stem>-push.toml` next to the settings, readable by
//! the user only: the device's token). While a client with that key is connected nothing is
//! sent: it sees what happens. Text is collected: 2 seconds after the first, at most once a
//! minute for each channel, its beginning only.
//!
//! The content is JSON ([`Note`]), encrypted with AES-256-GCM under a key made of the client's
//! ([`paxon_relay::protocol::push_key`]): nonce (12 bytes), ciphertext, tag (16 bytes). The app
//! words it.
//!
//! [`Command::SetPush`]: paxcore::Command::SetPush

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use paxcore::{
    ChannelNo, Console, DisconnectReason, Event, OutputKind, PushPlatform, PushTarget, SoundEvent,
};
use proto::Key;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};

use paxon_base::log;
use paxon_base::paths::sibling;
use paxon_link::clients::{Keys, LOCAL, same_name};

/// How long text is collected before the first notification of it.
const COLLECT: Duration = Duration::from_secs(2);
/// The least time between two notifications of text on a channel.
const TEXT_AGAIN: Duration = Duration::from_secs(60);
/// The characters of a text and of a file name told.
const MAX_TEXT: usize = 300;
const MAX_NAME: usize = 100;
/// The longest device token taken (the relay's limit).
const MAX_TOKEN: usize = 1024;

/// The file of the registrations for the settings file `settings`.
pub fn push_path(settings: &Path) -> PathBuf {
    sibling(settings, "push.toml")
}

/// What the app shows: `kind` "incoming" (a station has connected), "text", "disconnected"
/// (`reason`: "normal", "busy", "failure") or "transfer" (`file`, `result`: "done", "cancelled",
/// "failed").
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Note {
    /// The version of this content.
    v: u8,
    /// When it happened (seconds since 1970, UTC).
    at: u64,
    pub kind: &'static str,
    /// 0: not known (a transfer whose channel is gone).
    pub channel: usize,
    pub call: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "str::is_empty")]
    pub reason: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(skip_serializing_if = "str::is_empty")]
    pub result: &'static str,
}

/// A notification for the relay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub platform: &'static str,
    pub token: String,
    pub payload: Vec<u8>,
}

/// Text of a channel waiting to be told, and when that of before was.
#[derive(Default)]
struct Text {
    text: String,
    since: Option<Instant>,
    told: Option<Instant>,
}

impl Text {
    /// When it is to be told.
    fn due(&self) -> Option<Instant> {
        let first = self.since? + COLLECT;
        Some(self.told.map_or(first, |t| first.max(t + TEXT_AGAIN)))
    }
}

/// A client's registration.
#[derive(Serialize, Deserialize)]
struct Registered {
    client: String,
    /// Which key it was made with ([`mark`]): one made anew under the name is another client's.
    /// Empty: by a core up to 4.0.4065.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    key: String,
    #[serde(flatten)]
    target: PushTarget,
    #[serde(skip)]
    texts: BTreeMap<ChannelNo, Text>,
}

impl Registered {
    /// Whether it was made with `key`.
    fn is_of(&self, key: &Key) -> bool {
        self.key.is_empty() || self.key == mark(key)
    }
}

/// What tells `key` from another one without giving it away.
fn mark(key: &Key) -> String {
    let key = paxon_relay::protocol::push_key(key.as_bytes());
    let digest = ring::digest::digest(&ring::digest::SHA256, &key);
    digest.as_ref()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    #[serde(default, rename = "client")]
    clients: Vec<Registered>,
}

/// A channel as the notifications name it.
#[derive(Default)]
struct Channel {
    call: String,
    /// The file being transferred, until its end is told.
    file: String,
    /// A station has connected; told once the channel names it (`Event::Channel` follows).
    incoming: bool,
}

/// Hands a notification to the relay.
pub type Sink = Box<dyn Fn(Notification) + Send>;

/// The notifications of a core.
pub struct Push {
    path: PathBuf,
    keys: Keys,
    sink: Sink,
    file: File,
    channels: BTreeMap<ChannelNo, Channel>,
}

impl Push {
    /// The registrations of the file `path`, the keys of the clients, the way to the relay.
    pub fn new(path: PathBuf, keys: Keys, sink: Sink) -> Push {
        let file = match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|_| {
                // (the parser's message quotes the file: a token)
                log::error(format_args!("{}: not read", path.display()));
                File::default()
            }),
            Err(_) => File::default(),
        };
        Push { path, keys, sink, file, channels: BTreeMap::new() }
    }

    fn save(&self) {
        let saved = toml::to_string(&self.file)
            .map_err(|e| io::Error::other(e.to_string()))
            .and_then(|t| paxon_base::private::write_private(&self.path, t.as_bytes()));
        if let Err(e) = saved {
            log::error(format_args!("{}: {e}", self.path.display()));
        }
    }

    /// The client with the key `client`, which is `key`, wants the notifications of `target`
    /// (None: none).
    pub fn set(&mut self, client: &str, key: &Key, target: Option<PushTarget>) {
        let target = target.filter(|t| {
            let some = t.incoming || t.text || t.disconnected || t.transfer;
            some && client != LOCAL && !t.token.is_empty() && t.token.len() <= MAX_TOKEN
        });
        let Some(target) = target else {
            return self.forget(client);
        };
        let key = mark(key);
        let clients = &mut self.file.clients;
        let same = |r: &Registered| same_name(&r.client, client) && r.key == key;
        if clients.iter().any(|r| same(r) && r.target == target) {
            return;
        }
        // the same phone under another key (a new access line): told once, not twice
        clients.retain(|r| r.target.token != target.token && !same_name(&r.client, client));
        clients.push(Registered { client: client.into(), key, target, texts: BTreeMap::new() });
        self.save();
    }

    /// No more notifications for the key `client` (also when it is taken back or made anew).
    pub fn forget(&mut self, client: &str) {
        self.retain(|r| !same_name(&r.client, client));
    }

    /// Only the clients whose key is still the one `known` tells go on getting notifications.
    pub fn keep(&mut self, known: impl Fn(&str) -> Option<Key>) {
        self.retain(|r| known(&r.client).is_some_and(|k| r.is_of(&k)));
        // (from now on the key counts for those of before too)
        let mut marked = false;
        for r in self.file.clients.iter_mut().filter(|r| r.key.is_empty()) {
            if let Some(k) = known(&r.client) {
                r.key = mark(&k);
                marked = true;
            }
        }
        if marked {
            self.save();
        }
    }

    /// The push service no longer knows the device `token`.
    pub fn gone(&mut self, token: &str) {
        self.retain(|r| {
            let gone = r.target.token == token;
            if gone {
                log::info(format_args!("notifications for \"{}\" end: device gone", r.client));
            }
            !gone
        });
    }

    fn retain(&mut self, keep: impl FnMut(&Registered) -> bool) {
        let n = self.file.clients.len();
        self.file.clients.retain(keep);
        if self.file.clients.len() != n {
            self.save();
        }
    }

    /// A client with the key `client` has connected: it sees for itself what waited.
    pub fn connected(&mut self, client: &str) {
        for r in self.file.clients.iter_mut().filter(|r| same_name(&r.client, client)) {
            r.texts.clear();
        }
    }

    /// When [`Push::tick`] has something to do.
    pub fn due(&self) -> Option<Instant> {
        self.file.clients.iter().flat_map(|r| r.texts.values()).filter_map(Text::due).min()
    }

    /// Tells the texts that have waited long enough.
    pub fn tick(&mut self, now: Instant) {
        if self.due().is_none_or(|d| d > now) {
            return;
        }
        let mut notes = Vec::new();
        for r in &mut self.file.clients {
            for (channel, t) in &mut r.texts {
                if t.due().is_some_and(|d| d <= now) {
                    let call = self.channels.get(channel).map_or("", |c| &c.call);
                    notes.push((r.client.clone(), text_note(*channel, call, t)));
                    t.told = Some(now);
                }
            }
        }
        self.send(notes);
    }

    /// Takes an event of the core; `here` tells whether a client with that key is connected.
    pub fn take(&mut self, event: &Event, here: impl Fn(&str) -> bool, now: Instant) {
        // (what the channels are is followed without a registration too)
        match event {
            Event::Channel { info } => {
                if !info.call.is_empty() {
                    let c = self.channels.entry(info.channel).or_default();
                    c.call.clone_from(&info.call);
                    if std::mem::take(&mut c.incoming) {
                        let n = note("incoming", info.channel.get(), info.call.clone());
                        self.tell(&n, |t| t.incoming, here);
                    }
                }
            }
            Event::Transfer { channel, progress: Some(p) } => {
                let c = self.channels.entry(*channel).or_default();
                if c.file != p.file_name {
                    c.file.clone_from(&p.file_name);
                }
            }
            Event::Output {
                channel: Console::Channel(channel),
                kind: OutputKind::Received,
                text,
            } => {
                for r in &mut self.file.clients {
                    if r.target.text && !here(&r.client) {
                        collect(r.texts.entry(*channel).or_default(), text, now);
                    }
                }
            }
            Event::Connected { channel, outgoing } => {
                self.channels.entry(*channel).or_default().incoming = !outgoing;
            }
            Event::Disconnected { channel, reason } => {
                let reason = match reason {
                    DisconnectReason::Normal => "normal",
                    DisconnectReason::Busy => "busy",
                    DisconnectReason::LinkFailure => "failure",
                };
                let n = note("disconnected", channel.get(), self.call(*channel));
                self.last_texts(*channel, &here);
                self.tell(&Note { reason, ..n }, |t| t.disconnected, here);
            }
            Event::Sound { event, call } => {
                let result = match event {
                    SoundEvent::TransferSuccess => "done",
                    SoundEvent::TransferCancel => "cancelled",
                    SoundEvent::TransferError => "failed",
                    _ => return,
                };
                // the event names the station only: its channel is one with a transfer
                let call = call.clone().unwrap_or_default();
                let found =
                    self.channels.iter_mut().find(|(_, c)| c.call == call && !c.file.is_empty());
                // (taken: the next transfer names its file anew)
                let (channel, file) = found
                    .map_or((0, String::new()), |(n, c)| (n.get(), std::mem::take(&mut c.file)));
                let file = file.chars().take(MAX_NAME).collect();
                let n = note("transfer", channel, call);
                self.tell(&Note { file, result, ..n }, |t| t.transfer, here);
            }
            _ => {}
        }
    }

    fn call(&self, channel: ChannelNo) -> String {
        self.channels.get(&channel).map(|c| c.call.clone()).unwrap_or_default()
    }

    /// The text that still waits on `channel`, before the end of its connection is told.
    fn last_texts(&mut self, channel: ChannelNo, here: impl Fn(&str) -> bool) {
        let call = self.call(channel);
        let mut notes = Vec::new();
        for r in &mut self.file.clients {
            if let Some(mut t) = r.texts.remove(&channel)
                && t.since.is_some()
                && !here(&r.client)
            {
                notes.push((r.client.clone(), text_note(channel, &call, &mut t)));
            }
        }
        self.send(notes);
    }

    /// Sends `note` to the clients that want it and are not connected.
    fn tell(
        &mut self,
        note: &Note,
        wanted: impl Fn(&PushTarget) -> bool,
        here: impl Fn(&str) -> bool,
    ) {
        let to = self.file.clients.iter().filter(|r| wanted(&r.target) && !here(&r.client));
        let notes = to.map(|r| (r.client.clone(), note.clone())).collect();
        self.send(notes);
    }

    /// Encrypts the notes for their clients and hands them to the relay.
    fn send(&mut self, notes: Vec<(String, Note)>) {
        for (client, note) in notes {
            // (a key taken back meanwhile, see `Push::keep`, or the file cannot be read now)
            let Some(key) = (self.keys)(&client) else { continue };
            let Some(r) = self.file.clients.iter().find(|r| r.client == client && r.is_of(&key))
            else {
                continue;
            };
            let Some(payload) = sealed(&key, &note) else {
                log::error("a notification was not encrypted");
                continue;
            };
            let platform = match r.target.platform {
                PushPlatform::Android => "android",
                PushPlatform::Ios => "ios",
            };
            (self.sink)(Notification { platform, token: r.target.token.clone(), payload });
        }
    }
}

fn note(kind: &'static str, channel: usize, call: String) -> Note {
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Note { v: 1, at, kind, channel, call, ..Note::default() }
}

/// The note of the text collected in `t`, which is empty then.
fn text_note(channel: ChannelNo, call: &str, t: &mut Text) -> Note {
    t.since = None;
    let text = std::mem::take(&mut t.text).trim_end().to_string();
    Note { text, ..note("text", channel.get(), call.into()) }
}

/// Adds `text` to what waits in `t`, up to [`MAX_TEXT`] characters, without empty lines and
/// control characters.
fn collect(t: &mut Text, text: &str, now: Instant) {
    let mut left = MAX_TEXT.saturating_sub(t.text.chars().count());
    for c in text.chars() {
        if left == 0 {
            break;
        }
        if c == '\n' {
            if t.text.is_empty() || t.text.ends_with('\n') {
                continue;
            }
        } else if c.is_control() {
            continue;
        }
        t.text.push(c);
        left -= 1;
    }
    if t.since.is_none() && !t.text.trim().is_empty() {
        t.since = Some(now);
    }
}

/// `note` encrypted for the client with `key`.
fn sealed(key: &Key, note: &Note) -> Option<Vec<u8>> {
    let key = paxon_relay::protocol::push_key(key.as_bytes());
    let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).ok()?);
    let mut nonce = [0; 12];
    getrandom::fill(&mut nonce).ok()?;
    let mut bytes = serde_json::to_vec(note).ok()?;
    key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut bytes)
        .ok()?;
    Some([nonce.as_slice(), &bytes].concat())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use paxcore::testing::ch;
    use paxcore::{ChannelInfo, TransferProgress};

    use super::*;

    const KEY: [u8; 32] = [7; 32];

    /// A notification as the phone reads it.
    fn opened(payload: &[u8]) -> serde_json::Value {
        let key = paxon_relay::protocol::push_key(&KEY);
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).unwrap());
        let mut bytes = payload[12..].to_vec();
        let nonce = Nonce::assume_unique_for_key(payload[..12].try_into().unwrap());
        let text = key.open_in_place(nonce, Aad::empty(), &mut bytes).unwrap();
        serde_json::from_slice(text).unwrap()
    }

    struct Rig {
        push: Push,
        sent: Arc<Mutex<Vec<Notification>>>,
        now: Instant,
        here: bool,
        dir: tempfile::TempDir,
    }

    fn all(token: &str) -> PushTarget {
        PushTarget {
            platform: PushPlatform::Android,
            token: token.into(),
            incoming: true,
            text: true,
            disconnected: true,
            transfer: true,
        }
    }

    impl Rig {
        fn new() -> Rig {
            let dir = tempfile::tempdir().unwrap();
            let sent = Arc::new(Mutex::new(Vec::new()));
            let push = Rig::push(dir.path(), &sent);
            let mut r = Rig { push, sent, now: Instant::now(), here: false, dir };
            r.push.set("phone", &Key::from_bytes(KEY), Some(all("device")));
            r.take(&channel(2, "DL1ABC"));
            r
        }

        fn push(dir: &Path, sent: &Arc<Mutex<Vec<Notification>>>) -> Push {
            let sent = sent.clone();
            let keys: Keys =
                Arc::new(|name| same_name(name, "phone").then(|| Key::from_bytes(KEY)));
            let sink = Box::new(move |n| sent.lock().unwrap().push(n));
            Push::new(push_path(&dir.join("paxon.toml")), keys, sink)
        }

        fn take(&mut self, e: &Event) {
            let here = self.here;
            self.push.take(e, |_| here, self.now);
        }

        fn after(&mut self, d: Duration) {
            self.now += d;
            self.push.tick(self.now);
        }

        fn sent(&self) -> Vec<serde_json::Value> {
            let sent = std::mem::take(&mut *self.sent.lock().unwrap());
            sent.iter().map(|n| opened(&n.payload)).collect()
        }

        fn kinds(&self) -> Vec<String> {
            self.sent().iter().map(|n| n["kind"].as_str().unwrap().to_string()).collect()
        }
    }

    fn channel(no: u8, call: &str) -> Event {
        let info = ChannelInfo { channel: ch(no), call: call.into(), ..ChannelInfo::default() };
        Event::Channel { info }
    }

    fn text(t: &str) -> Event {
        Event::Output { channel: ch(2), kind: OutputKind::Received, text: t.into() }
    }

    fn ended() -> Event {
        Event::Disconnected { channel: ch(2), reason: DisconnectReason::LinkFailure }
    }

    #[test]
    fn a_station_connecting_is_told_an_own_connect_not() {
        let mut r = Rig::new();
        r.take(&Event::Connected { channel: ch(2), outgoing: true });
        assert!(r.sent().is_empty());
        // the channel still has the station of before
        r.take(&Event::Connected { channel: ch(2), outgoing: false });
        assert!(r.sent().is_empty());
        r.take(&channel(2, "DL2XYZ"));
        let n = r.sent();
        assert_eq!((n[0]["kind"].as_str(), n[0]["channel"].as_u64()), (Some("incoming"), Some(2)));
        assert_eq!(n[0]["call"], "DL2XYZ");
        r.take(&channel(2, "DL2XYZ"));
        assert!(r.sent().is_empty());
        assert!(n[0]["at"].as_u64().unwrap() > 1_700_000_000);
    }

    #[test]
    fn text_is_collected_and_told_once_a_minute() {
        let mut r = Rig::new();
        r.take(&text("\n\nHallo\x07 Ulf\n"));
        r.take(&text("\nWie geht's?\n"));
        r.after(Duration::from_secs(1));
        assert!(r.sent().is_empty());
        r.after(Duration::from_secs(1));
        assert_eq!(r.sent()[0]["text"], "Hallo Ulf\nWie geht's?");
        assert_eq!(r.push.due(), None);
        r.take(&text("noch da?\n"));
        r.after(Duration::from_secs(30));
        assert!(r.sent().is_empty());
        r.take(&text("73\n"));
        r.after(Duration::from_secs(30));
        assert_eq!(r.sent()[0]["text"], "noch da?\n73");
        // own text and messages of the program are none, nor is the monitor
        for (channel, kind) in [
            (ch(2), OutputKind::Sent),
            (ch(2), OutputKind::Status),
            (Console::Monitor, OutputKind::Received),
        ] {
            r.take(&Event::Output { channel, kind, text: "x".into() });
        }
        assert_eq!(r.push.due(), None);
    }

    #[test]
    fn a_long_text_is_cut_and_fits_the_relay() {
        let mut r = Rig::new();
        r.take(&text(&"\u{1F4E1}".repeat(5000)));
        r.after(COLLECT);
        assert!(r.sent.lock().unwrap()[0].payload.len() <= paxon_relay::protocol::MAX_PUSH);
        assert_eq!(r.sent()[0]["text"].as_str().unwrap().chars().count(), MAX_TEXT);
    }

    #[test]
    fn the_last_text_comes_before_the_end_of_the_connection() {
        let mut r = Rig::new();
        r.take(&text("73\n"));
        r.take(&ended());
        assert_eq!(r.kinds(), ["text", "disconnected"]);
        assert_eq!(r.push.due(), None);
    }

    #[test]
    fn a_transfer_names_its_file_and_channel() {
        let mut r = Rig::new();
        let progress = TransferProgress { file_name: "bild.jpg".into(), ..Default::default() };
        r.take(&Event::Transfer { channel: ch(2), progress: Some(progress) });
        r.take(&Event::Transfer { channel: ch(2), progress: None });
        let sound = |event| Event::Sound { event, call: Some("DL1ABC".into()) };
        r.take(&sound(SoundEvent::TransferStart));
        r.take(&sound(SoundEvent::TransferSuccess));
        let n = r.sent();
        assert_eq!(n.len(), 1);
        assert_eq!(n[0]["file"], "bild.jpg");
        assert_eq!(n[0]["result"], "done");
        assert_eq!(n[0]["channel"], 2);
        // the next one does not take the name of this
        r.take(&sound(SoundEvent::TransferError));
        assert_eq!(r.sent()[0].get("file"), None);
    }

    #[test]
    fn a_client_that_is_connected_gets_none() {
        let mut r = Rig::new();
        r.take(&text("vorher\n"));
        r.here = true;
        r.push.connected("Phone");
        r.take(&Event::Connected { channel: ch(2), outgoing: false });
        r.take(&channel(2, "DL1ABC"));
        r.take(&text("dabei\n"));
        r.after(TEXT_AGAIN);
        assert!(r.sent().is_empty());
        r.here = false;
        r.take(&text("danach\n"));
        r.after(COLLECT);
        assert_eq!(r.sent()[0]["text"], "danach");
    }

    #[test]
    fn only_what_the_client_wants() {
        let mut r = Rig::new();
        r.push.set(
            "phone",
            &Key::from_bytes(KEY),
            Some(PushTarget { text: false, disconnected: false, ..all("device") }),
        );
        r.take(&text("Hallo\n"));
        r.take(&ended());
        assert!(r.sent().is_empty() && r.push.due().is_none());
        r.take(&Event::Connected { channel: ch(2), outgoing: false });
        r.take(&channel(2, "DL1ABC"));
        assert_eq!(r.kinds(), ["incoming"]);
    }

    #[test]
    fn registrations_are_kept_and_end() {
        let mut r = Rig::new();
        // kept across a start of the core
        r.push = Rig::push(r.dir.path(), &r.sent);
        r.take(&ended());
        assert_eq!(r.kinds(), ["disconnected"]);
        // another device in its place
        r.push.set("PHONE", &Key::from_bytes(KEY), Some(all("new")));
        r.push.gone("device");
        r.take(&ended());
        assert_eq!(r.sent.lock().unwrap()[0].token, "new");
        r.sent.lock().unwrap().clear();
        // the device is gone: none, after a start neither
        r.push.gone("new");
        r.take(&ended());
        r.push = Rig::push(r.dir.path(), &r.sent);
        r.take(&ended());
        assert!(r.sent().is_empty());
        // nor for the local key, a key there is not, or with nothing wanted
        r.push.set(LOCAL, &Key::from_bytes(KEY), Some(all("a")));
        r.push.set("stranger", &Key::from_bytes(KEY), Some(all("b")));
        r.take(&ended());
        assert!(r.sent().is_empty());
        // (its key may only not be readable: it goes once the keys are known)
        assert_eq!(r.push.file.clients.len(), 1);
        r.push.keep(|name| (name == "phone").then(|| Key::from_bytes(KEY)));
        assert!(r.push.file.clients.is_empty());
        r.push.set("phone", &Key::from_bytes(KEY), Some(all("c")));
        r.push.set("phone", &Key::from_bytes(KEY), None);
        assert!(r.push.file.clients.is_empty());
    }

    /// The key of the phone is made anew on the command line, which does not tell the core: what
    /// is sent would be for the phone that has the key now, and go to the one before.
    #[test]
    fn a_registration_ends_with_its_key() {
        let mut r = Rig::new();
        let other = Key::from_bytes([8; 32]);
        r.push.keep(|_| Some(Key::from_bytes(KEY)));
        assert_eq!(r.push.file.clients.len(), 1);
        // nothing goes out before the keys are looked at
        r.push.set("phone", &other, Some(all("device")));
        r.take(&ended());
        assert!(r.sent().is_empty());
        r.push.keep(|_| Some(Key::from_bytes(KEY)));
        assert!(r.push.file.clients.is_empty());
        // one of a core before does not tell its key: the one there is now counts
        r.push.set("phone", &other, Some(all("device")));
        r.push.file.clients[0].key.clear();
        r.push.save();
        r.push = Rig::push(r.dir.path(), &r.sent);
        r.push.keep(|_| Some(Key::from_bytes(KEY)));
        r.take(&ended());
        assert_eq!(r.kinds(), ["disconnected"]);
        r.push = Rig::push(r.dir.path(), &r.sent);
        r.push.keep(|_| Some(other.clone()));
        assert!(r.push.file.clients.is_empty());
    }

    #[test]
    fn one_device_has_one_registration() {
        let mut r = Rig::new();
        r.push.set("phone 2", &Key::from_bytes(KEY), Some(all("device")));
        let names: Vec<_> = r.push.file.clients.iter().map(|c| c.client.as_str()).collect();
        assert_eq!(names, ["phone 2"]);
    }
}
