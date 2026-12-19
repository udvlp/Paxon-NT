//! The protocol over a stream (TCP), blocking: [`connect`] for a client, [`accept`] for the
//! core, then a [`Sender`] and a [`Receiver`] that may run in threads of their own; [`stop`]
//! pulls the emergency brake ([`crate::brake`]).

use std::io::{Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::brake::{self, NONCE_LEN, PROOF_LEN};
use crate::frame::{self, read_frame, read_frame_up_to, write_frame};
use crate::noise::{self, Initiator, Opener, Sealer};
use crate::upgrade;
use crate::{Error, Hello, Key, PRELUDE_LEN, Prelude, Role, VERSION, decode, try_encode};

/// The longest key name.
pub const MAX_KEY_NAME: usize = 64;
/// The longest message of the Noise handshake (an ephemeral key and an empty payload: 48
/// bytes) and of a program version told before it.
const MAX_HANDSHAKE: usize = 1024;

/// The Noise prolog: both preludes and the key name, so that none of them can be changed on
/// the way.
fn prolog(client: &[u8; PRELUDE_LEN], core: &[u8; PRELUDE_LEN], key_name: &str) -> Vec<u8> {
    [client.as_slice(), core, key_name.as_bytes()].concat()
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

/// The client's side: prelude, key name, Noise, [`Hello`]. `reader` and `writer` are the two
/// ends of one stream (`TcpStream::try_clone`).
pub fn connect<R: Read, W: Write>(
    reader: R,
    writer: W,
    role: Role,
    key: (&str, &Key),
    hello: &Hello,
) -> Result<Connected<R, W>, Error> {
    connect_with(VERSION, reader, writer, role, key, hello)
}

/// [`connect`] as a client of protocol `version`.
pub(crate) fn connect_with<R: Read, W: Write>(
    version: u16,
    mut reader: R,
    mut writer: W,
    role: Role,
    (key_name, key): (&str, &Key),
    hello: &Hello,
) -> Result<Connected<R, W>, Error> {
    if key_name.len() > MAX_KEY_NAME {
        return Err(Error::UnknownKey(key_name.into()));
    }
    let mine = Prelude { version, role }.to_bytes();
    writer.write_all(&mine)?;
    writer.flush()?;
    let mut theirs = [0; PRELUDE_LEN];
    reader.read_exact(&mut theirs)?;
    let core = Prelude::parse(&theirs)?;
    if core.role != Role::Core {
        return Err(Error::NotPaxon);
    }
    let fits = match role {
        Role::App => core.version.abs_diff(version) <= 1 && core.version <= version,
        _ => core.version == version,
    };
    if !fits {
        // the core refused: its program version follows
        let program = read_frame_up_to(&mut reader, MAX_HANDSHAKE).ok();
        let program = program.and_then(|f| String::from_utf8(f).ok());
        return Err(Error::Version {
            protocol: core.version,
            program: program.unwrap_or_default(),
        });
    }
    write_frame(&mut writer, key_name.as_bytes())?;
    let (i, first) = Initiator::start(key, &prolog(&mine, &theirs, key_name))?;
    write_frame(&mut writer, &first)?;
    // a core without the key closes: no answer
    let answer = read_frame_up_to(&mut reader, MAX_HANDSHAKE).map_err(|e| match e {
        Error::Io(_) => Error::UnknownKey(key_name.into()),
        e => e,
    })?;
    let session = i.finish(&answer)?;
    let mut sender = Sender { writer, sealer: session.sealer };
    let mut receiver = Receiver { reader, opener: session.opener };
    sender.send(hello)?;
    let hello = receiver.receive()?;
    Ok(Connected { sender, receiver, hello, version: core.version })
}

/// Asks the core on the other end to stop (the emergency brake), proved with its key named
/// [`brake::STOP_KEY`]; Ok: it agreed and is ending.
pub fn stop<R: Read, W: Write>(mut reader: R, mut writer: W, key: &Key) -> Result<(), Error> {
    writer.write_all(&brake::stop_prelude())?;
    writer.flush()?;
    let mut nonce = [0; NONCE_LEN];
    reader.read_exact(&mut nonce)?;
    writer.write_all(&brake::proof(key, &nonce))?;
    writer.flush()?;
    let mut answer = [0];
    match reader.read_exact(&mut answer) {
        Ok(()) if answer[0] == brake::AGREED => Ok(()),
        Ok(()) => Err(Error::NotPaxon),
        Err(_) => Err(Error::Crypto),
    }
}

/// Asks the core on the other end to install `version` (an update request, [`upgrade`]),
/// proved with the key `key` named `key_name`: its answer and the reason it gives.
pub fn request_update<R: Read, W: Write>(
    mut reader: R,
    mut writer: W,
    (key_name, key): (&str, &Key),
    version: &str,
) -> Result<(upgrade::Answer, String), Error> {
    writer.write_all(&upgrade::update_prelude())?;
    writer.flush()?;
    // a core older than update requests closes here
    let mut nonce = [0; NONCE_LEN];
    reader.read_exact(&mut nonce).map_err(|_| Error::NoUpdate)?;
    let mut out = frame::frame(key_name.as_bytes());
    out.extend(frame::frame(version.as_bytes()));
    out.extend(upgrade::proof(key, &nonce, version));
    writer.write_all(&out)?;
    writer.flush()?;
    // a key the core does not know or a proof that does not hold: it closes
    let mut answer = [0];
    reader.read_exact(&mut answer).map_err(|_| Error::UnknownKey(key_name.into()))?;
    let answer = upgrade::Answer::of(answer[0]).ok_or(Error::NotPaxon)?;
    let reason = read_short(&mut reader, upgrade::MAX_REASON)?;
    Ok((answer, String::from_utf8_lossy(&reason).into_owned()))
}

/// A frame of at most `max` bytes.
fn read_short(r: &mut impl Read, max: usize) -> Result<Vec<u8>, Error> {
    read_frame_up_to(r, max)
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

impl<W: Write> UpdateRequest<W> {
    /// Tells the client `answer` and `reason` (empty with [`upgrade::Answer::Started`]).
    pub fn answer(mut self, answer: upgrade::Answer, reason: &str) -> Result<(), Error> {
        let reason = &reason.as_bytes()[..reason.len().min(upgrade::MAX_REASON)];
        let mut out = vec![answer as u8];
        out.extend(frame::frame(reason));
        self.writer.write_all(&out)?;
        self.writer.flush()?;
        Ok(())
    }
}

/// A client the core has accepted.
pub struct Accepted<R, W> {
    pub connected: Connected<R, W>,
    pub role: Role,
    /// The name of the key the client used.
    pub key_name: String,
}

/// The core's side. `keys` gives the key of a name (None: unknown or revoked). A client of
/// another protocol version gets the core's prelude and `hello.program` and the error. A stop
/// request is answered here and reported as [`Incoming::Stop`] once its proof holds.
pub fn accept<R: Read, W: Write>(
    mut reader: R,
    mut writer: W,
    keys: impl Fn(&str) -> Option<Key>,
    hello: &Hello,
) -> Result<Incoming<R, W>, Error> {
    let mut theirs = [0; PRELUDE_LEN];
    reader.read_exact(&mut theirs)?;
    if brake::is_stop(&theirs) {
        let key = keys(brake::STOP_KEY).ok_or_else(|| Error::UnknownKey(brake::STOP_KEY.into()))?;
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|e| Error::Io(std::io::Error::other(e)))?;
        writer.write_all(&nonce)?;
        writer.flush()?;
        let mut proof = [0; PROOF_LEN];
        reader.read_exact(&mut proof)?;
        if !brake::holds(&key, &nonce, &proof) {
            return Err(Error::Crypto);
        }
        writer.write_all(&[brake::AGREED])?;
        writer.flush()?;
        return Ok(Incoming::Stop);
    }
    if upgrade::is_update(&theirs) {
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|e| Error::Io(std::io::Error::other(e)))?;
        writer.write_all(&nonce)?;
        writer.flush()?;
        let name = read_short(&mut reader, upgrade::MAX_KEY_NAME)?;
        let name = String::from_utf8(name).map_err(|_| Error::NotPaxon)?;
        let version = read_short(&mut reader, upgrade::MAX_VERSION)?;
        let version = String::from_utf8(version).map_err(|_| Error::NotPaxon)?;
        let mut proof = [0; PROOF_LEN];
        reader.read_exact(&mut proof)?;
        let key = keys(&name).ok_or_else(|| Error::UnknownKey(name.clone()))?;
        if !upgrade::holds(&key, &nonce, &version, &proof) || !upgrade::is_version(&version) {
            return Err(Error::Crypto);
        }
        return Ok(Incoming::Update(UpdateRequest { key_name: name, version, writer }));
    }
    let client = Prelude::parse(&theirs)?;
    let Some(version) = crate::session_version(VERSION, client) else {
        writer.write_all(&Prelude::new(Role::Core).to_bytes())?;
        write_frame(&mut writer, hello.program.as_bytes())?;
        return Err(Error::Version { protocol: client.version, program: String::new() });
    };
    let mine = Prelude { version, role: Role::Core }.to_bytes();
    writer.write_all(&mine)?;
    writer.flush()?;
    // (short frames before the key is proved: no peer makes the core wait for megabytes)
    let name = read_short(&mut reader, MAX_KEY_NAME)?;
    let key_name = String::from_utf8(name).map_err(|_| Error::NotPaxon)?;
    let key = keys(&key_name).ok_or_else(|| Error::UnknownKey(key_name.clone()))?;
    let first = read_short(&mut reader, MAX_HANDSHAKE)?;
    let (session, answer) = noise::respond(&key, &prolog(&theirs, &mine, &key_name), &first)?;
    write_frame(&mut writer, &answer)?;
    let mut sender = Sender { writer, sealer: session.sealer };
    let mut receiver = Receiver { reader, opener: session.opener };
    let theirs: Hello = receiver.receive()?;
    sender.send(hello)?;
    let connected = Connected { sender, receiver, hello: theirs, version };
    Ok(Incoming::Client(Accepted { connected, role: client.role, key_name }))
}

/// Sends messages: CBOR, sealed, framed.
pub struct Sender<W> {
    writer: W,
    sealer: Sealer,
}

impl<W: Write> Sender<W> {
    pub fn send<T: Serialize>(&mut self, message: &T) -> Result<(), Error> {
        let sealed = self.sealer.seal(&try_encode(message)?)?;
        write_frame(&mut self.writer, &sealed)
    }
}

/// Receives messages.
pub struct Receiver<R> {
    reader: R,
    opener: Opener,
}

impl<R> Receiver<R> {
    /// The stream read from (its timeouts).
    pub fn get_ref(&self) -> &R {
        &self.reader
    }
}

impl<R: Read> Receiver<R> {
    pub fn receive<T: DeserializeOwned>(&mut self) -> Result<T, Error> {
        let sealed = read_frame(&mut self.reader)?;
        decode(&self.opener.open(&sealed)?)
    }
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    use super::*;
    use crate::{ToClient, ToCore};

    type Tcp = Connected<TcpStream, TcpStream>;

    fn hello(name: &str) -> Hello {
        Hello { program: "4.0.4034".into(), name: name.into(), knows: vec![] }
    }

    /// A core with the key "laptop" on a port of its own, and a client of `version` and `role`
    /// with `key`; what each got.
    fn run(
        version: u16,
        role: Role,
        key: (&str, Key),
    ) -> (Result<Accepted<TcpStream, TcpStream>, Error>, Result<Tcp, Error>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let core = thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            let keys = |name: &str| (name == "laptop").then(|| Key::from_bytes([1; 32]));
            accept(s.try_clone().unwrap(), s, keys, &hello("core")).map(|i| match i {
                Incoming::Client(a) => a,
                Incoming::Stop | Incoming::Update(_) => panic!("no stop or update asked"),
            })
        });
        let s = TcpStream::connect(addr).unwrap();
        let client =
            connect_with(version, s.try_clone().unwrap(), s, role, (key.0, &key.1), &hello("pc"));
        (core.join().unwrap(), client)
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
        let big = "x".repeat(300_000);
        c.sender.send(&ToClient::Event { seq: 7, event: big.clone() }).unwrap();
        let got: ToClient<String> = client.receiver.receive().unwrap();
        assert_eq!(got, ToClient::Event { seq: 7, event: big });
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

    /// The brake with the local key stops the core; with another key it does not, and the
    /// client hears no agreement.
    #[test]
    fn the_brake_stops_the_core_with_the_local_key_only() {
        for (key, agreed) in [([9; 32], true), ([8; 32], false)] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let core = thread::spawn(move || {
                let (s, _) = listener.accept().unwrap();
                let keys = |name: &str| (name == "local").then(|| Key::from_bytes([9; 32]));
                let got = accept(s.try_clone().unwrap(), s, keys, &hello("core"));
                matches!(got, Ok(Incoming::Stop))
            });
            let s = TcpStream::connect(addr).unwrap();
            let asked = stop(s.try_clone().unwrap(), s, &Key::from_bytes(key));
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
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let core = thread::spawn(move || {
                let (s, _) = listener.accept().unwrap();
                let keys = |name: &str| (name == "laptop").then(|| Key::from_bytes([1; 32]));
                match accept(s.try_clone().unwrap(), s, keys, &hello("core")) {
                    Ok(Incoming::Update(r)) => {
                        let asked = (r.key_name.clone(), r.version.clone());
                        r.answer(upgrade::Answer::NoWay, "a tar.gz").unwrap();
                        Some(asked)
                    }
                    _ => None,
                }
            });
            let s = TcpStream::connect(addr).unwrap();
            let key = Key::from_bytes(key);
            let answer = request_update(s.try_clone().unwrap(), s, ("laptop", &key), version);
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
