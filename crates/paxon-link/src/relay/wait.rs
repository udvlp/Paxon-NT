//! A thread with a WebSocket waits for its socket and for the other threads at once: for what
//! the pump of a client's way ([`super::client::pumped`]) and the core's link to the relay do.

use std::io;
use std::net::TcpStream;
use std::num::NonZeroUsize;
use std::thread;
use std::time::Duration;

use polling::{Events, Poller};

/// Ends the wait of the one thread that waits with it.
pub struct Bell(Option<Poller>);

impl Default for Bell {
    fn default() -> Bell {
        Bell(Poller::new().ok())
    }
}

impl Bell {
    /// One of a system that does not let a thread wait: it looks now and then.
    #[cfg(test)]
    pub(super) fn broken() -> Bell {
        Bell(None)
    }

    /// The waiting thread looks again. Called after every change it is to see: rung while
    /// nobody waits, it ends the next wait at once, so nothing is missed.
    pub fn ring(&self) {
        if let Some(p) = &self.0 {
            let _ = p.notify();
        }
    }

    /// Waits until [`Bell::ring`], for `limit` at most.
    pub fn wait(&self, limit: Duration) {
        let waited = match &self.0 {
            Some(p) => p.wait(&mut events(), Some(limit)).is_ok(),
            None => false,
        };
        if !waited {
            thread::sleep(limit);
        }
    }
}

fn events() -> Events {
    Events::with_capacity(NonZeroUsize::new(4).unwrap())
}

/// A socket to wait for, registered with the bell as long as this lives.
pub struct Socket<'a> {
    watched: Option<Watched<'a>>,
    look: Duration,
}

struct Watched<'a> {
    poller: &'a Poller,
    /// A handle of its own: the WebSocket has the other.
    tcp: TcpStream,
    events: Events,
}

impl<'a> Socket<'a> {
    /// Where the system does not let it wait for `tcp`, a wait is a pause of `look`.
    pub fn new(bell: &'a Bell, tcp: &TcpStream, look: Duration) -> Socket<'a> {
        Socket { watched: bell.0.as_ref().and_then(|p| Watched::new(p, tcp).ok()), look }
    }

    /// Waits until the socket can be read or written, as asked, until [`Bell::ring`] or for
    /// `limit`. Only after a read (and a write) that would have blocked: what TLS and the
    /// WebSocket have read already the socket does not tell of again.
    pub fn wait(&mut self, read: bool, write: bool, limit: Option<Duration>) {
        let waited = self.watched.as_mut().is_some_and(|w| w.wait(read, write, limit).is_ok());
        if !waited {
            thread::sleep(limit.map_or(self.look, |l| l.min(self.look)));
        }
    }
}

impl<'a> Watched<'a> {
    fn new(poller: &'a Poller, tcp: &TcpStream) -> io::Result<Watched<'a>> {
        let tcp = tcp.try_clone()?;
        // SAFETY: the socket is open until `drop` has taken it out of the poller.
        unsafe { poller.add(&tcp, polling::Event::none(0))? };
        Ok(Watched { poller, tcp, events: events() })
    }

    fn wait(&mut self, read: bool, write: bool, limit: Option<Duration>) -> io::Result<()> {
        // (an event is told once and then has to be asked for again. With nothing asked for it
        // stays at that: a connection that broke would end every wait at once)
        if read || write {
            self.poller.modify(&self.tcp, polling::Event::new(0, read, write))?;
        }
        self.events.clear();
        self.poller.wait(&mut self.events, limit).map(|_| ())
    }
}

impl Drop for Watched<'_> {
    fn drop(&mut self) {
        let _ = self.poller.delete(&self.tcp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use portable::time::Instant;
    use std::sync::Arc;

    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn a_bell_ends_a_wait() {
        let bell = Arc::new(Bell::default());
        // rung before: the next wait only
        bell.ring();
        let begun = Instant::now();
        bell.wait(LONG);
        assert!(begun.elapsed() < LONG / 2);
        let begun = Instant::now();
        bell.wait(Duration::from_millis(100));
        assert!(begun.elapsed() >= Duration::from_millis(80));
        // rung meanwhile, without a socket and with one, one after the other
        for _ in 0..3 {
            let ringing = {
                let bell = bell.clone();
                thread::spawn(move || {
                    for _ in 0..2 {
                        thread::sleep(Duration::from_millis(100));
                        bell.ring();
                    }
                })
            };
            let begun = Instant::now();
            bell.wait(LONG);
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            Socket::new(&bell, &near, LONG).wait(true, false, None);
            assert!(begun.elapsed() < LONG / 2);
            ringing.join().unwrap();
        }
    }

    #[test]
    fn a_wait_without_a_poller_is_a_pause() {
        let begun = Instant::now();
        let bell = Bell::broken();
        bell.wait(Duration::from_millis(20));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let mut s = Socket::new(&bell, &near, Duration::from_millis(20));
        s.wait(true, false, None);
        s.wait(true, false, Some(Duration::from_millis(5)));
        assert!(begun.elapsed() >= Duration::from_millis(40));
        assert!(begun.elapsed() < LONG / 2);
    }
}
