//! The notification service of the Linux desktops, over the session bus.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::dbus::{self, Address, Method, Writer};
use super::{Clicked, Note};

const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
const BUS: &str = "org.freedesktop.DBus";
/// The program's desktop file, whose name and icon the desktops show.
const DESKTOP_ENTRY: &str = "app.paxon.Paxon";
/// How long the bus may take for its part of the login.
const LOGIN: Duration = Duration::from_secs(5);

enum Ask {
    Show(Note),
    Clear,
}

/// Hands the notes to a thread, which has the connection to the bus.
pub struct Shown(Sender<Ask>);

impl Shown {
    pub fn new(clicked: Clicked) -> Shown {
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new()
            .name("notifications".into())
            .spawn(move || run(&rx, &clicked));
        Shown(tx)
    }

    pub fn show(&mut self, note: Note) {
        let _ = self.0.send(Ask::Show(note));
    }

    pub fn clear(&mut self) {
        let _ = self.0.send(Ask::Clear);
    }
}

/// Carries out what is asked for, over a connection made anew once the one before is broken.
fn run(asked: &Receiver<Ask>, clicked: &Clicked) {
    let mut bus: Option<Bus> = None;
    for ask in asked {
        // (nothing to clear without a connection)
        if bus.is_none() && matches!(ask, Ask::Show(_)) {
            bus = Bus::connect(clicked.clone()).ok();
        }
        if let Some(b) = &mut bus
            && b.carry_out(&ask).is_err()
        {
            bus = None;
        }
    }
}

/// What the notifications are about, shared with the thread that reads.
#[derive(Default)]
struct Ids {
    /// The calls of `Notify` without their answer yet, by serial: the channel.
    asked: HashMap<u32, usize>,
    /// The notifications shown, by channel.
    shown: HashMap<usize, u32>,
}

struct Bus {
    stream: UnixStream,
    serial: u32,
    /// The service takes markup in the text, so that its characters are escaped.
    markup: bool,
    ids: Arc<Mutex<Ids>>,
}

impl Bus {
    fn connect(clicked: Clicked) -> io::Result<Bus> {
        let mut stream = open()?;
        stream.set_read_timeout(Some(LOGIN))?;
        stream.set_write_timeout(Some(LOGIN))?;
        login(&mut stream)?;
        let mut b = Bus { stream, serial: 0, markup: false, ids: Arc::default() };
        let mut buf = Vec::new();
        b.call(BUS, "/org/freedesktop/DBus", "Hello", "", &[])?;
        let mut body = Writer::default();
        body.str(&format!("type='signal',interface='{NOTIFICATIONS}'"));
        b.call(BUS, "/org/freedesktop/DBus", "AddMatch", "s", &body.into_body())?;
        let asked = b.notifications("GetCapabilities", "", &[])?;
        b.markup = loop {
            let m = read_message(&mut b.stream, &mut buf)?;
            if m.reply_to == Some(asked) {
                let can = m.reader().strings().unwrap_or_default();
                // (an error is no reply: there is no such service)
                if m.kind != dbus::REPLY {
                    return Err(io::ErrorKind::NotFound.into());
                }
                break can.contains(&"body-markup");
            }
        };
        b.stream.set_read_timeout(None)?;
        let (stream, ids) = (b.stream.try_clone()?, b.ids.clone());
        std::thread::Builder::new()
            .name("notifications read".into())
            .spawn(move || listen(stream, buf, &ids, &clicked))?;
        Ok(b)
    }

    fn call(
        &mut self,
        destination: &str,
        path: &str,
        member: &str,
        signature: &str,
        body: &[u8],
    ) -> io::Result<u32> {
        self.serial += 1;
        let method = Method { destination, path, interface: destination, member };
        self.stream.write_all(&dbus::call(self.serial, method, signature, body))?;
        Ok(self.serial)
    }

    fn notifications(&mut self, member: &str, signature: &str, body: &[u8]) -> io::Result<u32> {
        self.call(NOTIFICATIONS, "/org/freedesktop/Notifications", member, signature, body)
    }

    fn carry_out(&mut self, ask: &Ask) -> io::Result<()> {
        let ids = self.ids.clone();
        // (held while the call goes out: its answer finds the channel then)
        let mut ids = ids.lock().unwrap_or_else(PoisonError::into_inner);
        match ask {
            Ask::Show(note) => {
                let mut w = Writer::default();
                w.str("Paxon");
                w.u32(ids.shown.get(&note.channel).copied().unwrap_or(0));
                w.str("paxon");
                w.str(&note.title);
                w.str(&if self.markup { escape(&note.text) } else { note.text.clone() });
                // a click on the notification itself
                w.array(4, |w| {
                    w.str("default");
                    w.str("");
                });
                w.array(8, |w| {
                    w.string_entry("desktop-entry", DESKTOP_ENTRY);
                    w.string_entry("category", "im.received");
                });
                // how long it shows: the desktop's setting (-1)
                w.u32(u32::MAX);
                let serial = self.notifications("Notify", "susssasa{sv}i", &w.into_body())?;
                ids.asked.insert(serial, note.channel);
            }
            Ask::Clear => {
                ids.asked.clear();
                for (_, id) in ids.shown.drain() {
                    let mut w = Writer::default();
                    w.u32(id);
                    self.notifications("CloseNotification", "u", &w.into_body())?;
                }
            }
        }
        Ok(())
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        // ends the thread that reads
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

/// Reads until the connection ends: the ids of the notifications, clicks on them.
fn listen(mut stream: UnixStream, mut buf: Vec<u8>, ids: &Mutex<Ids>, clicked: &Clicked) {
    while let Ok(m) = read_message(&mut stream, &mut buf) {
        let mut r = m.reader();
        let mut ids = ids.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(channel) = m.reply_to.and_then(|s| ids.asked.remove(&s)) {
            if m.kind == dbus::REPLY
                && let Some(id) = r.u32()
            {
                ids.shown.insert(channel, id);
            }
        } else if m.kind == dbus::SIGNAL && m.interface == NOTIFICATIONS {
            let Some(id) = r.u32() else { continue };
            let Some(channel) = ids.shown.iter().find(|(_, i)| **i == id).map(|(c, _)| *c) else {
                continue;
            };
            match m.member.as_str() {
                "ActionInvoked" => {
                    drop(ids);
                    clicked(channel);
                }
                "NotificationClosed" => {
                    ids.shown.remove(&channel);
                }
                _ => {}
            }
        }
    }
    // the connection is broken: the next note finds out as it is written
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

fn read_message(stream: &mut UnixStream, buf: &mut Vec<u8>) -> io::Result<dbus::Message> {
    loop {
        if let Some(m) = dbus::message(buf).map_err(|()| io::ErrorKind::InvalidData)? {
            return Ok(m);
        }
        read_some(stream, buf)?;
    }
}

fn read_some(stream: &mut UnixStream, buf: &mut Vec<u8>) -> io::Result<()> {
    let mut piece = [0; 4096];
    match stream.read(&mut piece)? {
        0 => Err(io::ErrorKind::UnexpectedEof.into()),
        n => {
            buf.extend_from_slice(&piece[..n]);
            Ok(())
        }
    }
}

/// The connection to the bus of the session: at `DBUS_SESSION_BUS_ADDRESS`, else where systemd
/// has it.
fn open() -> io::Result<UnixStream> {
    let mut at =
        std::env::var("DBUS_SESSION_BUS_ADDRESS").map(|a| dbus::addresses(&a)).unwrap_or_default();
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        at.push(Address::Path(std::path::Path::new(&dir).join("bus")));
    }
    let mut last = io::ErrorKind::NotFound.into();
    for a in at {
        match connect(&a) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn connect(a: &Address) -> io::Result<UnixStream> {
    match a {
        Address::Path(p) => UnixStream::connect(p),
        #[cfg(target_os = "linux")]
        Address::Abstract(name) => {
            use std::os::linux::net::SocketAddrExt;
            let a = std::os::unix::net::SocketAddr::from_abstract_name(name)?;
            UnixStream::connect_addr(&a)
        }
        #[cfg(not(target_os = "linux"))]
        Address::Abstract(_) => Err(io::ErrorKind::Unsupported.into()),
    }
}

/// Logs in as the user the process runs as, whom the bus sees at the socket.
fn login(stream: &mut UnixStream) -> io::Result<()> {
    let uid = portable::fs::metadata("/proc/self")?.uid().to_string();
    let hex: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
    stream.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes())?;
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n") {
        if answer.len() > 4096 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        read_some(stream, &mut answer)?;
    }
    if !answer.starts_with(b"OK ") {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    stream.write_all(b"BEGIN\r\n")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
