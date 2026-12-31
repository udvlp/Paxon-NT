//! The protocol over a message transport (a WebSocket, [`crate::ws`], or a relay session),
//! blocking: [`connect`] for a client, [`accept`] for the core, then a [`Sender`] and a
//! [`Receiver`] that may run in threads of their own; [`stop`] pulls the emergency brake
//! ([`crate::brake`]), [`request_update`] asks for an update ([`crate::upgrade`]).
//!
//! Every unit is one message of the transport: the preludes, the key name, each message of the
//! Noise handshake, the program version told on a refusal, each Noise message after the
//! handshake. A message of the protocol ([`Hello`], [`ToCore`](crate::ToCore),
//! [`ToClient`](crate::ToClient)) goes in pieces of at most [`PIECE_DATA`] bytes, each sealed
//! as one Noise message whose plain text starts with [`MORE`] or, in its last piece, [`LAST`]:
//! the end of a message is authenticated (K-6). The last piece of a message that was deflated
//! before it was cut into pieces starts with [`LAST_DEFLATED`] instead; only a side whose
//! [`Hello`] says so gets one.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::brake::{self, NONCE_LEN, PROOF_LEN};
use crate::client::{Greeted, Handshake, Packer, Progress, Unpacker, closed};
use crate::noise::{self, NOISE_MAX, PIECE};
use crate::upgrade;
use crate::wire::{ReadMessage, WriteMessage};
use crate::{Error, Hello, Key, PRELUDE_LEN, Prelude, Role, VERSION, decode, try_encode};

/// The longest key name.
pub const MAX_KEY_NAME: usize = 64;
/// The longest message of the Noise handshake (an ephemeral key and an empty payload: 48
/// bytes) and of a program version told before it.
pub(crate) const MAX_HANDSHAKE: usize = 1024;
/// The longest message of the protocol taken (a page of a journal, the station database); a
/// longer one ends the connection.
pub const MAX_MESSAGE: usize = 16 << 20;
/// The first byte of a piece's plain text: more pieces follow, or this is the last one.
pub const MORE: u8 = 0;
pub const LAST: u8 = 1;
/// As [`LAST`], and the message is deflated (raw deflate, RFC 1951).
pub const LAST_DEFLATED: u8 = 2;
/// The bytes of a message in one piece.
pub const PIECE_DATA: usize = PIECE - 1;

/// The Noise prolog: both preludes and the key name, so that none of them can be changed on
/// the way.
pub(crate) fn prolog(
    client: &[u8; PRELUDE_LEN],
    core: &[u8; PRELUDE_LEN],
    key_name: &str,
) -> Vec<u8> {
    [client.as_slice(), core, key_name.as_bytes()].concat()
}

/// A message of exactly `N` bytes.
fn read_exact<const N: usize>(r: &mut impl ReadMessage) -> Result<[u8; N], Error> {
    r.read_message(N)?.try_into().map_err(|_| Error::NotPaxon)
}

/// A message of at most `max` bytes.
fn read_short(r: &mut impl ReadMessage, max: usize) -> Result<Vec<u8>, Error> {
    r.read_message(max)
}

/// An encrypted connection after the handshake.
pub struct Connected<R, W> {
    pub sender: Sender<W>,
    pub receiver: Receiver<R>,
    /// The other side's [`Hello`].
    pub hello: Hello,
    /// The protocol version of the session.
    pub version: u16,
}

/// The client's side: prelude, key name, Noise, [`Hello`].
pub fn connect<R: ReadMessage, W: WriteMessage>(
    reader: R,
    writer: W,
    role: Role,
    key: (&str, &Key),
    hello: &Hello,
) -> Result<Connected<R, W>, Error> {
    connect_with(VERSION, reader, writer, role, key, hello)
}

/// [`connect`] as a client of protocol `version` (the app of another version; tests).
pub fn connect_with<R: ReadMessage, W: WriteMessage>(
    version: u16,
    mut reader: R,
    mut writer: W,
    role: Role,
    key: (&str, &Key),
    hello: &Hello,
) -> Result<Connected<R, W>, Error> {
    let (mut handshake, first) = Handshake::start(version, role, key, hello)?;
    writer.write_message(&first)?;
    loop {
        let message = reader.read_message(handshake.longest()).map_err(|e| handshake.ended(e))?;
        match handshake.receive(&message)? {
            Progress::More => {}
            Progress::Send(out) => {
                for m in out {
                    writer.write_message(&m)?;
                }
            }
            Progress::Done(g) => {
                let Greeted { packer, unpacker, hello, version } = *g;
                let sender = Sender { writer, packer };
                let receiver = Receiver { reader, unpacker };
                return Ok(Connected { sender, receiver, hello, version });
            }
        }
    }
}

/// Asks the core on the other end to stop (the emergency brake), proved with its key named
/// [`brake::STOP_KEY`]; Ok: it agreed and is ending.
pub fn stop<R: ReadMessage, W: WriteMessage>(
    mut reader: R,
    mut writer: W,
    key: &Key,
) -> Result<(), Error> {
    writer.write_message(&brake::stop_prelude())?;
    let nonce: [u8; NONCE_LEN] = read_exact(&mut reader)?;
    writer.write_message(&brake::proof(key, &nonce))?;
    match read_exact::<1>(&mut reader) {
        Ok([brake::AGREED]) => Ok(()),
        Ok(_) => Err(Error::NotPaxon),
        Err(_) => Err(Error::Crypto),
    }
}

/// Asks the core on the other end to install `version` (an update request, [`upgrade`]),
/// proved with the key `key` named `key_name`: its answer and the reason it gives.
pub fn request_update<R: ReadMessage, W: WriteMessage>(
    mut reader: R,
    mut writer: W,
    (key_name, key): (&str, &Key),
    version: &str,
) -> Result<(upgrade::Answer, String), Error> {
    writer.write_message(&upgrade::update_prelude())?;
    // a core older than update requests closes here
    let nonce: [u8; NONCE_LEN] = read_exact(&mut reader).map_err(|_| Error::NoUpdate)?;
    writer.write_message(key_name.as_bytes())?;
    writer.write_message(version.as_bytes())?;
    writer.write_message(&upgrade::proof(key, &nonce, version))?;
    // a key the core does not know or a proof that does not hold: it closes
    let answer = read_short(&mut reader, 1 + upgrade::MAX_REASON).map_err(|e| match e {
        Error::Io(e) if closed(&e) => Error::UnknownKey(key_name.into()),
        e => e,
    })?;
    let (&code, reason) = answer.split_first().ok_or(Error::NotPaxon)?;
    let answer = upgrade::Answer::of(code).ok_or(Error::NotPaxon)?;
    Ok((answer, String::from_utf8_lossy(reason).into_owned()))
}

/// What came in.
pub enum Incoming<R, W> {
    Client(Accepted<R, W>),
    /// The emergency brake, proved: the core is to end as `Shutdown { keep_links: true }` does.
    Stop,
    /// An update request, proved: the core answers it with [`UpdateRequest::answer`].
    Update(UpdateRequest<W>),
}

/// An update request whose proof holds.
pub struct UpdateRequest<W> {
    /// The name of the key the client used.
    pub key_name: String,
    /// The version to install, `MAJOR.MINOR.BUILD` ([`upgrade::is_version`]).
    pub version: String,
    writer: W,
}

impl<W: WriteMessage> UpdateRequest<W> {
    /// Tells the client `answer` and `reason` (empty with [`upgrade::Answer::Started`]).
    pub fn answer(mut self, answer: upgrade::Answer, reason: &str) -> Result<(), Error> {
        let mut end = reason.len().min(upgrade::MAX_REASON);
        while !reason.is_char_boundary(end) {
            end -= 1;
        }
        let mut out = vec![answer as u8];
        out.extend_from_slice(&reason.as_bytes()[..end]);
        self.writer.write_message(&out)
    }
}

/// A client the core has accepted.
pub struct Accepted<R, W> {
    pub connected: Connected<R, W>,
    pub role: Role,
    /// The name of the key the client used.
    pub key_name: String,
}

/// The core's side. `keys` gives the key of a name (None: unknown or revoked); `prev`, the
/// version before [`VERSION`] if the core keeps its messages for apps (K-2,
/// [`crate::session_version`]). A client of another protocol version gets the core's prelude
/// and `hello.program` and the error. A stop request is answered here and reported as
/// [`Incoming::Stop`] once its proof holds.
pub fn accept<R: ReadMessage, W: WriteMessage>(
    mut reader: R,
    mut writer: W,
    keys: impl Fn(&str) -> Option<Key>,
    hello: &Hello,
    prev: Option<u16>,
) -> Result<Incoming<R, W>, Error> {
    let theirs: [u8; PRELUDE_LEN] = read_exact(&mut reader)?;
    if brake::is_stop(&theirs) {
        let key = keys(brake::STOP_KEY).ok_or_else(|| Error::UnknownKey(brake::STOP_KEY.into()))?;
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|e| Error::Io(std::io::Error::other(e)))?;
        writer.write_message(&nonce)?;
        let proof: [u8; PROOF_LEN] = read_exact(&mut reader)?;
        if !brake::holds(&key, &nonce, &proof) {
            return Err(Error::Crypto);
        }
        writer.write_message(&[brake::AGREED])?;
        return Ok(Incoming::Stop);
    }
    if upgrade::is_update(&theirs) {
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|e| Error::Io(std::io::Error::other(e)))?;
        writer.write_message(&nonce)?;
        let name = read_short(&mut reader, upgrade::MAX_KEY_NAME)?;
        let name = String::from_utf8(name).map_err(|_| Error::NotPaxon)?;
        let version = read_short(&mut reader, upgrade::MAX_VERSION)?;
        let version = String::from_utf8(version).map_err(|_| Error::NotPaxon)?;
        let proof: [u8; PROOF_LEN] = read_exact(&mut reader)?;
        let key = keys(&name).ok_or_else(|| Error::UnknownKey(name.clone()))?;
        if !upgrade::holds(&key, &nonce, &version, &proof) || !upgrade::is_version(&version) {
            return Err(Error::Crypto);
        }
        return Ok(Incoming::Update(UpdateRequest { key_name: name, version, writer }));
    }
    let client = Prelude::parse(&theirs)?;
    let Some(version) = crate::session_version(VERSION, prev, client) else {
        writer.write_message(&Prelude::new(Role::Core).to_bytes())?;
        writer.write_message(hello.program.as_bytes())?;
        return Err(Error::Version { protocol: client.version, program: String::new() });
    };
    let mine = Prelude { version, role: Role::Core }.to_bytes();
    writer.write_message(&mine)?;
    // (short messages before the key is proved: no peer makes the core wait for megabytes)
    let name = read_short(&mut reader, MAX_KEY_NAME)?;
    let key_name = String::from_utf8(name).map_err(|_| Error::NotPaxon)?;
    let key = keys(&key_name).ok_or_else(|| Error::UnknownKey(key_name.clone()))?;
    let first = read_short(&mut reader, MAX_HANDSHAKE)?;
    let (session, answer) = noise::respond(&key, &prolog(&theirs, &mine, &key_name), &first)?;
    writer.write_message(&answer)?;
    let mut sender = Sender { writer, packer: Packer::new(session.sealer) };
    let mut receiver = Receiver { reader, unpacker: Unpacker::new(session.opener) };
    let theirs = Hello::read(&receiver.receive_bytes()?)?;
    let mine = Hello { protocol: VERSION, deflate: true, ..hello.clone() };
    sender.send_bytes(&mine.write()?)?;
    sender.packer.deflate = theirs.deflate;
    let connected = Connected { sender, receiver, hello: theirs, version };
    Ok(Incoming::Client(Accepted { connected, role: client.role, key_name }))
}

/// Sends messages: CBOR, in pieces, sealed.
pub struct Sender<W> {
    writer: W,
    packer: Packer,
}

impl<W: WriteMessage> Sender<W> {
    pub fn send<T: Serialize>(&mut self, message: &T) -> Result<(), Error> {
        self.send_bytes(&try_encode(message)?)
    }

    /// Sends a message that is CBOR already ([`try_encode`]).
    pub fn send_bytes(&mut self, plain: &[u8]) -> Result<(), Error> {
        self.packer.pack_to(plain, |sealed| self.writer.write_message(&sealed))
    }

    /// Says goodbye: what was sent before still goes.
    pub fn close(&mut self) {
        self.writer.close();
    }
}

/// Receives messages.
pub struct Receiver<R> {
    reader: R,
    unpacker: Unpacker,
}

impl<R> Receiver<R> {
    /// The transport read from (its timeouts).
    pub fn get_ref(&self) -> &R {
        &self.reader
    }
}

impl<R: ReadMessage> Receiver<R> {
    pub fn receive<T: DeserializeOwned>(&mut self) -> Result<T, Error> {
        decode(&self.receive_bytes()?)
    }

    /// The next message as it came, for [`decode`].
    pub fn receive_bytes(&mut self) -> Result<Vec<u8>, Error> {
        loop {
            let sealed = self.reader.read_message(NOISE_MAX)?;
            if let Some(message) = self.unpacker.take(&sealed)? {
                return Ok(message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    use super::*;
    use crate::noise::Initiator;
    use crate::ws::{self, WsReader, WsWriter};
    use crate::{ToClient, ToCore};

    type Ws = (WsReader<TcpStream>, WsWriter<TcpStream>);
    type Tcp = Connected<WsReader<TcpStream>, WsWriter<TcpStream>>;
    type TcpAccepted = Accepted<WsReader<TcpStream>, WsWriter<TcpStream>>;

    fn hello(name: &str) -> Hello {
        Hello { program: "4.0.4034".into(), name: name.into(), ..Hello::default() }
    }

    /// A core's WebSocket on a port of its own (`then` with it in a thread) and a client's.
    fn ws_pair<T: Send + 'static>(
        then: impl FnOnce(Ws) -> T + Send + 'static,
    ) -> (Ws, thread::JoinHandle<T>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let core = thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            let (r, w, _) = ws::server(s.try_clone().unwrap(), s, |_| Ok(())).unwrap();
            then((r, w))
        });
        let (_, r, w) = ws::dial(&addr, std::time::Duration::from_secs(5)).unwrap();
        ((r, w), core)
    }

    /// A core with the key "laptop", and a client of `version` and `role` with `key`; what each
    /// got.
    fn run(
        version: u16,
        role: Role,
        key: (&str, Key),
    ) -> (Result<TcpAccepted, Error>, Result<Tcp, Error>) {
        run_with(None, version, role, key)
    }

    /// [`run`] with a core that keeps the messages of `prev` for apps.
    fn run_with(
        prev: Option<u16>,
        version: u16,
        role: Role,
        key: (&str, Key),
    ) -> (Result<TcpAccepted, Error>, Result<Tcp, Error>) {
        let ((r, w), core) = ws_pair(move |(r, w)| {
            let keys = |name: &str| (name == "laptop").then(|| Key::from_bytes([1; 32]));
            accept(r, w, keys, &hello("core"), prev).map(|i| match i {
                Incoming::Client(a) => a,
                Incoming::Stop | Incoming::Update(_) => panic!("no stop or update asked"),
            })
        });
        let client = connect_with(version, r, w, role, (key.0, &key.1), &hello("pc"));
        (core.join().unwrap(), client)
    }

    /// A core that closes does not know the key; one that is silent (a slow or broken line) has
    /// said nothing of it.
    #[test]
    fn a_silent_core_has_not_refused_the_key() {
        for closes in [true, false] {
            let (tx, held) = std::sync::mpsc::channel();
            let ((r, w), core) = ws_pair(move |(mut r, mut w)| {
                r.read_message(PRELUDE_LEN).unwrap();
                w.write_message(&Prelude::new(Role::Core).to_bytes()).unwrap();
                r.read_message(MAX_KEY_NAME).unwrap();
                r.read_message(MAX_HANDSHAKE).unwrap();
                if !closes {
                    tx.send((r, w)).unwrap();
                }
            });
            let wait = std::time::Duration::from_millis(300);
            r.get_ref().set_read_timeout(Some(wait)).unwrap();
            let key = Key::from_bytes([1; 32]);
            let e = connect(r, w, Role::Desktop, ("laptop", &key), &hello("pc")).err().unwrap();
            assert_eq!(matches!(e, Error::UnknownKey(_)), closes, "{e}");
            core.join().unwrap();
            drop(held);
        }
    }

    /// The same for one asked to update itself.
    #[test]
    fn a_silent_core_has_not_refused_the_key_of_an_update() {
        for closes in [true, false] {
            let (tx, held) = std::sync::mpsc::channel();
            let ((r, w), core) = ws_pair(move |(mut r, mut w)| {
                r.read_message(upgrade::update_prelude().len()).unwrap();
                w.write_message(&[7; NONCE_LEN]).unwrap();
                for _ in 0..3 {
                    r.read_message(MAX_HANDSHAKE).unwrap();
                }
                if !closes {
                    tx.send((r, w)).unwrap();
                }
            });
            let wait = std::time::Duration::from_millis(300);
            r.get_ref().set_read_timeout(Some(wait)).unwrap();
            let key = Key::from_bytes([1; 32]);
            let e = request_update(r, w, ("laptop", &key), "4.0.1").err().unwrap();
            assert_eq!(matches!(e, Error::UnknownKey(_)), closes, "{e}");
            core.join().unwrap();
            drop(held);
        }
    }

    #[test]
    fn client_and_core_talk_after_the_handshake() {
        let (core, client) = run(VERSION, Role::Desktop, ("laptop", Key::from_bytes([1; 32])));
        let core = core.unwrap();
        let mut client = client.unwrap();
        assert_eq!(core.key_name, "laptop");
        assert_eq!(core.role, Role::Desktop);
        assert_eq!(core.connected.hello.name, "pc");
        assert_eq!(client.hello.name, "core");
        assert_eq!(client.version, VERSION);
        let mut c = core.connected;
        client.sender.send(&ToCore::Command { command: "SetChannels".to_string() }).unwrap();
        let got: ToCore<String> = c.receiver.receive().unwrap();
        assert_eq!(got, ToCore::Command { command: "SetChannels".into() });
        // in one piece and in several, written while they are read
        let sizes = [10, PIECE_DATA - 20, PIECE_DATA * 2, 300_000];
        let writer = thread::spawn(move || {
            for n in sizes {
                c.sender.send(&ToClient::Event { seq: 7, event: "x".repeat(n) }).unwrap();
            }
            c
        });
        for n in sizes {
            let got: ToClient<String> = client.receiver.receive().unwrap();
            assert_eq!(got, ToClient::Event { seq: 7, event: "x".repeat(n) });
        }
        writer.join().unwrap();
    }

    /// The transport's messages in memory.
    #[derive(Default)]
    struct Out(Vec<Vec<u8>>);
    impl WriteMessage for Out {
        fn write_message(&mut self, m: &[u8]) -> Result<(), Error> {
            self.0.push(m.to_vec());
            Ok(())
        }
    }
    struct In(std::collections::VecDeque<Vec<u8>>);
    impl ReadMessage for In {
        fn read_message(&mut self, _: usize) -> Result<Vec<u8>, Error> {
            self.0.pop_front().ok_or(Error::Io(std::io::ErrorKind::UnexpectedEof.into()))
        }
    }

    /// Both sides say in their Hello that they read deflated messages; a peer that does not say
    /// so (an older one) gets none.
    #[test]
    fn long_messages_are_deflated_for_a_side_that_reads_them() {
        let (core, client) = run(VERSION, Role::Desktop, ("laptop", Key::from_bytes([1; 32])));
        let (core, client) = (core.unwrap().connected, client.unwrap());
        assert!(core.hello.deflate && client.hello.deflate);
        assert!(core.sender.packer.deflate && client.sender.packer.deflate);

        #[derive(Serialize)]
        struct Older {
            program: String,
            name: String,
        }
        let older = Older { program: "4.0.4069".into(), name: "pc".into() };
        assert!(!Hello::read(&try_encode(&older).unwrap()).unwrap().deflate);

        let long = ToClient::Event { seq: 1, event: "a page of the journal ".repeat(10_000) };
        for (deflate, pieces) in [(false, 4), (true, 1)] {
            let key = Key::from_bytes([5; 32]);
            let (i, first) = Initiator::start(&key, b"p").unwrap();
            let (core, answer) = noise::respond(&key, b"p", &first).unwrap();
            let client = i.finish(&answer).unwrap();
            let mut s = Sender { writer: Out::default(), packer: Packer::new(core.sealer) };
            s.packer.deflate = deflate;
            s.send(&long).unwrap();
            s.send(&ToClient::<String>::Heartbeat).unwrap();
            assert_eq!(s.writer.0.len(), pieces + 1);
            let unpacker = Unpacker::new(client.opener);
            let mut r = Receiver { reader: In(s.writer.0.into()), unpacker };
            assert_eq!(r.receive::<ToClient<String>>().unwrap(), long);
            assert_eq!(r.receive::<ToClient<String>>().unwrap(), ToClient::Heartbeat);
        }
    }

    /// The end of a message is sealed with it: pieces put together otherwise do not open
    /// (K-6).
    #[test]
    fn the_end_of_a_message_is_authenticated() {
        let key = Key::from_bytes([5; 32]);
        let (i, first) = Initiator::start(&key, b"p").unwrap();
        let (core, answer) = noise::respond(&key, b"p", &first).unwrap();
        let client = i.finish(&answer).unwrap();
        // the pieces of two messages, as a writer would send them
        let mut s = Sender { writer: Out(Vec::new()), packer: Packer::new(client.sealer) };
        // (CBOR: three bytes before a text of this length)
        s.send(&"a".repeat(PIECE_DATA - 3)).unwrap();
        s.send(&"b".to_string()).unwrap();
        assert_eq!(s.writer.0.len(), 2);
        // as sent: both read
        let mut r = Receiver {
            reader: In(s.writer.0.clone().into()),
            unpacker: Unpacker::new(core.opener),
        };
        assert_eq!(r.receive::<String>().unwrap().len(), PIECE_DATA - 3);
        assert_eq!(r.receive::<String>().unwrap(), "b");
        // a piece taken away or one put twice: the nonce no longer fits
        let (i, first) = Initiator::start(&key, b"p").unwrap();
        let (core, answer) = noise::respond(&key, b"p", &first).unwrap();
        let _ = i.finish(&answer).unwrap();
        let mut r = Receiver {
            reader: In(vec![s.writer.0[1].clone()].into()),
            unpacker: Unpacker::new(core.opener),
        };
        assert!(matches!(r.receive::<String>(), Err(Error::Crypto)));
    }

    #[test]
    fn a_wrong_or_unknown_key_gets_no_connection() {
        let (core, client) = run(VERSION, Role::Desktop, ("laptop", Key::from_bytes([2; 32])));
        assert!(matches!(core, Err(Error::Crypto)));
        assert!(client.is_err());
        let (core, client) = run(VERSION, Role::Desktop, ("phone", Key::from_bytes([1; 32])));
        assert!(matches!(core, Err(Error::UnknownKey(n)) if n == "phone"));
        assert!(matches!(client, Err(Error::UnknownKey(n)) if n == "phone"));
    }

    #[test]
    fn another_protocol_version_is_told_with_the_program_version() {
        let key = || ("laptop", Key::from_bytes([1; 32]));
        let (core, client) = run(VERSION + 1, Role::Desktop, key());
        assert!(matches!(core, Err(Error::Version { protocol, .. }) if protocol == VERSION + 1));
        match client {
            Err(Error::Version { protocol, program }) => {
                assert_eq!(protocol, VERSION);
                assert_eq!(program, "4.0.4034");
            }
            _ => panic!("refused"),
        }
        // the app one version ahead speaks the core's
        let (core, client) = run(VERSION + 1, Role::App, key());
        assert_eq!(core.unwrap().connected.version, VERSION);
        assert_eq!(client.unwrap().version, VERSION);
        let (_, client) = run(VERSION + 2, Role::App, key());
        assert!(matches!(client, Err(Error::Version { .. })));
    }

    /// An app one version behind is served where the core keeps that version, in it, and
    /// hears in the core's `Hello` which version is newest; elsewhere it is refused (K-2).
    #[test]
    fn an_app_one_behind_is_served_where_the_core_keeps_its_version() {
        let key = || ("laptop", Key::from_bytes([1; 32]));
        let (core, client) = run(VERSION - 1, Role::App, key());
        assert!(matches!(core, Err(Error::Version { protocol, .. }) if protocol == VERSION - 1));
        assert!(matches!(client, Err(Error::Version { protocol, .. }) if protocol == VERSION));
        let (core, client) = run_with(Some(VERSION - 1), VERSION - 1, Role::App, key());
        let (core, client) = (core.unwrap(), client.unwrap());
        assert_eq!(core.connected.version, VERSION - 1);
        assert_eq!(core.connected.hello.protocol, VERSION - 1);
        assert_eq!(client.version, VERSION - 1);
        assert_eq!(client.hello.protocol, VERSION, "the app learns that a newer one is due");
        // the window is not served in it
        let (_, client) = run_with(Some(VERSION - 1), VERSION - 1, Role::Desktop, key());
        assert!(matches!(client, Err(Error::Version { .. })));
    }

    /// The brake with the local key stops the core; with another key it does not, and the
    /// client hears no agreement.
    #[test]
    fn the_brake_stops_the_core_with_the_local_key_only() {
        for (key, agreed) in [([9; 32], true), ([8; 32], false)] {
            let ((r, w), core) = ws_pair(|(r, w)| {
                let keys = |name: &str| (name == "local").then(|| Key::from_bytes([9; 32]));
                matches!(accept(r, w, keys, &hello("core"), None), Ok(Incoming::Stop))
            });
            let asked = stop(r, w, &Key::from_bytes(key));
            assert_eq!(asked.is_ok(), agreed);
            assert_eq!(core.join().unwrap(), agreed);
        }
    }

    /// An update request with a client's key reaches the core, which answers it; with a
    /// wrong key or a version that is none, the core closes.
    #[test]
    fn an_update_request_is_proved_and_answered() {
        for (key, version, taken) in
            [([1; 32], "4.0.4040", true), ([2; 32], "4.0.4040", false), ([1; 32], "4.0", false)]
        {
            let ((r, w), core) = ws_pair(|(r, w)| {
                let keys = |name: &str| (name == "laptop").then(|| Key::from_bytes([1; 32]));
                match accept(r, w, keys, &hello("core"), None) {
                    Ok(Incoming::Update(r)) => {
                        let asked = (r.key_name.clone(), r.version.clone());
                        r.answer(upgrade::Answer::NoWay, "a tar.gz").unwrap();
                        Some(asked)
                    }
                    _ => None,
                }
            });
            let key = Key::from_bytes(key);
            let answer = request_update(r, w, ("laptop", &key), version);
            let asked = core.join().unwrap();
            if taken {
                assert_eq!(asked, Some(("laptop".into(), version.into())));
                assert_eq!(answer.unwrap(), (upgrade::Answer::NoWay, "a tar.gz".into()));
            } else {
                assert_eq!(asked, None);
                assert!(answer.is_err());
            }
        }
    }
}
