//! The core's listener for other computers ([`Network`]): at the address of `general.listen`,
//! changed while the core runs (a window changes the setting) and tried again while the core
//! cannot listen there (the network not up yet, the port taken). The core's own listener, at
//! which the windows of its computer find it (the lock file), is another one and stays.

use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use paxcore::Reach;

use paxon_base::log;

/// How often the core tries again to listen at an address where it could not.
pub const LISTEN_AGAIN: Duration = Duration::from_secs(10);

/// Serves a listener in a thread of its own until the flag is set.
pub type Spawn = Box<dyn Fn(TcpListener, Arc<AtomicBool>) + Send>;

/// The listener for other computers and how it stands.
#[derive(Default)]
pub struct Network {
    /// The address set, with its port ("0.0.0.0:7040"); empty: none.
    want: String,
    /// The core's own listener, given on the command line (`--listen`): the setting does not
    /// change it.
    fixed: Option<SocketAddr>,
    /// Listening at this address; the flag ends its thread.
    on: Option<(SocketAddr, Arc<AtomicBool>)>,
    /// Bound at the start, served once the server runs.
    pending: Option<TcpListener>,
    /// Why the core does not listen at `want`.
    error: String,
    /// When it tries again.
    again: Option<Instant>,
}

impl Network {
    /// The core's own listener at `at`, given on the command line.
    pub fn fixed(at: SocketAddr) -> Network {
        Network { fixed: Some(at), ..Network::default() }
    }

    /// For the address `want` of the settings, with the result of the first try at the start.
    pub fn at_start(want: String, first: Result<TcpListener, String>) -> Network {
        let mut n = Network { want, ..Network::default() };
        match first {
            Ok(l) => n.pending = Some(l),
            Err(e) => n.failed(e),
        }
        n
    }

    /// The listener bound at the start, served now.
    pub(crate) fn start(&mut self, spawn: &Spawn) {
        if let Some(l) = self.pending.take() {
            self.serve(l, spawn);
        }
    }

    /// The address set is `want` now (with its port; empty: none): listened at at once.
    pub(crate) fn set(&mut self, want: String, spawn: &Spawn) {
        if self.fixed.is_some() || want == self.want {
            return;
        }
        self.stop();
        self.error.clear();
        self.again = None;
        self.want = want;
        if self.want.is_empty() {
            log::notice("only this computer reaches the core now");
        } else {
            self.try_now(spawn);
        }
    }

    /// When it is to be tried again.
    pub(crate) fn again(&self) -> Option<Instant> {
        self.again
    }

    /// Tries again if it is time.
    pub(crate) fn retry(&mut self, spawn: &Spawn) {
        if self.again.is_some_and(|t| Instant::now() >= t) {
            self.again = None;
            self.try_now(spawn);
        }
    }

    fn try_now(&mut self, spawn: &Spawn) {
        match TcpListener::bind(&self.want) {
            Ok(l) => self.serve(l, spawn),
            Err(e) => self.failed(e.to_string()),
        }
    }

    fn failed(&mut self, error: String) {
        // (said once, not at every try)
        if self.error != error {
            log::error(format_args!(
                "{}: {error}; only this computer reaches the core (tried again every {} s)",
                self.want,
                LISTEN_AGAIN.as_secs()
            ));
        }
        self.error = error;
        self.again = Some(Instant::now() + LISTEN_AGAIN);
    }

    fn serve(&mut self, l: TcpListener, spawn: &Spawn) {
        let Ok(at) = l.local_addr() else { return };
        log::notice(format_args!("listens for other computers on {at}"));
        self.error.clear();
        let flag = Arc::new(AtomicBool::new(false));
        spawn(l, flag.clone());
        self.on = Some((at, flag));
    }

    /// Ends the listener (the core ends, or another address is set).
    pub(crate) fn stop(&mut self) {
        if let Some((at, flag)) = self.on.take() {
            flag.store(true, Ordering::SeqCst);
            // wakes it to see it should end
            let at = paxon_link::lock::reachable(at);
            std::thread::spawn(move || {
                let _ = TcpStream::connect_timeout(&at, Duration::from_secs(1));
            });
        }
    }

    /// How other computers reach the core now.
    pub fn reach(&self) -> Reach {
        if let Some(at) = self.fixed {
            return Reach {
                listen: at.to_string(),
                listening: true,
                error: String::new(),
                addresses: addresses(at),
                port: at.port(),
                fixed: true,
            };
        }
        let at = self.on.as_ref().map(|(a, _)| *a);
        Reach {
            listen: self.want.clone(),
            listening: at.is_some(),
            error: self.error.clone(),
            addresses: at.map(addresses).unwrap_or_default(),
            port: at.map(|a| a.port()).unwrap_or_default(),
            fixed: false,
        }
    }
}

/// The addresses at which others reach a core listening at `at`: that address, or for every
/// network the one this computer has in the network of its default route (none on loopback).
fn addresses(at: SocketAddr) -> Vec<String> {
    let ip = at.ip();
    if ip.is_loopback() {
        return Vec::new();
    }
    if !ip.is_unspecified() {
        return vec![ip.to_string()];
    }
    // the address the system would send from to the internet (TEST-NET and documentation
    // addresses: a UDP socket connected sends nothing)
    let (bind, to) =
        if at.is_ipv4() { ("0.0.0.0:0", "203.0.113.1:9") } else { ("[::]:0", "[2001:db8::1]:9") };
    UdpSocket::bind(bind)
        .and_then(|s| {
            s.connect(to)?;
            s.local_addr()
        })
        .ok()
        .map(|a| a.ip())
        .filter(|ip| !ip.is_unspecified() && !ip.is_loopback())
        .map(|ip| vec![ip.to_string()])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// A spawn that keeps the listeners it was given.
    fn kept() -> (Spawn, Arc<Mutex<Vec<SocketAddr>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        let spawn: Spawn = Box::new(move |l, _| s.lock().unwrap().push(l.local_addr().unwrap()));
        (spawn, seen)
    }

    #[test]
    fn another_address_is_listened_at_at_once() {
        let (spawn, seen) = kept();
        let mut n = Network::default();
        assert!(!n.reach().listening);
        n.set("127.0.0.1:0".into(), &spawn);
        let r = n.reach();
        assert!(r.listening && r.error.is_empty() && r.port != 0, "{r:?}");
        assert_eq!(seen.lock().unwrap().len(), 1);
        // the same again: nothing new
        n.set("127.0.0.1:0".into(), &spawn);
        assert_eq!(seen.lock().unwrap().len(), 1);
        n.set(String::new(), &spawn);
        assert!(!n.reach().listening);
        assert!(n.again().is_none());
    }

    #[test]
    fn a_port_in_use_is_tried_again() {
        let (spawn, seen) = kept();
        let taken = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = taken.local_addr().unwrap().to_string();
        let mut n = Network::default();
        n.set(at.clone(), &spawn);
        let r = n.reach();
        assert!(!r.listening && !r.error.is_empty(), "{r:?}");
        assert!(n.again().is_some());
        drop(taken);
        n.again = Some(Instant::now());
        n.retry(&spawn);
        assert!(n.reach().listening);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_fixed_address_stays() {
        let (spawn, _) = kept();
        let mut n = Network::fixed("192.0.2.1:7040".parse().unwrap());
        n.set("0.0.0.0:7040".into(), &spawn);
        let r = n.reach();
        assert!(r.fixed && r.listening && r.port == 7040, "{r:?}");
        assert_eq!(r.addresses, ["192.0.2.1"]);
    }
}
