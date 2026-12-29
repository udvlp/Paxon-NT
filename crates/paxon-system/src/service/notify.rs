//! systemd's notification (`sd_notify`) over the datagram socket `NOTIFY_SOCKET`, without
//! libsystemd: `READY=1` once the core listens, `WATCHDOG=1` at half of `WATCHDOG_USEC`,
//! `STOPPING=1` at the end.

use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use paxon_base::log;

/// Sends `state` to `socket` (a path, or an abstract name after `@`).
pub fn send_to(socket: &str, state: &str) -> std::io::Result<()> {
    let s = UnixDatagram::unbound()?;
    if let Some(name) = socket.strip_prefix('@') {
        let addr = SocketAddr::from_abstract_name(name.as_bytes())?;
        s.send_to_addr(state.as_bytes(), &addr)?;
    } else {
        s.send_to(state.as_bytes(), socket)?;
    }
    Ok(())
}

/// Sends `state` to systemd, if it started the program and waits for it.
pub fn send(state: &str) -> bool {
    match std::env::var("NOTIFY_SOCKET") {
        Ok(socket) if !socket.is_empty() => send_to(&socket, state).is_ok(),
        _ => false,
    }
}

/// The interval of the watchdog for this process: half of `WATCHDOG_USEC`.
pub fn watchdog_interval(usec: Option<&str>, pid: Option<&str>) -> Option<Duration> {
    if pid.is_some_and(|p| p.parse::<u32>().ok() != Some(std::process::id())) {
        return None;
    }
    let usec = usec?.parse::<u64>().ok().filter(|u| *u > 0)?;
    Some(Duration::from_micros(usec / 2))
}

/// The service ends: whether it goes on is no longer asked.
static ENDS: AtomicBool = AtomicBool::new(false);

/// Tells the watchdog `every` so often that the service goes on, while `alive` says so or it
/// ends; `send` tells it.
fn watch(every: Duration, alive: impl Fn() -> bool, send: impl Fn(&str) -> bool) {
    let mut hangs = false;
    loop {
        std::thread::sleep(every);
        let goes_on = ENDS.load(Ordering::Relaxed) || alive();
        if goes_on {
            send("WATCHDOG=1");
        } else if !hangs {
            log::error("the core hangs: the watchdog is no longer told, systemd starts it anew");
        }
        hangs = !goes_on;
    }
}

pub fn stopping() {
    ENDS.store(true, Ordering::Relaxed);
    send("STOPPING=1");
}

pub fn ready(alive: impl Fn() -> bool + Send + 'static) {
    if !send("READY=1\nSTATUS=listening") {
        return;
    }
    let usec = std::env::var("WATCHDOG_USEC").ok();
    let pid = std::env::var("WATCHDOG_PID").ok();
    if let Some(every) = watchdog_interval(usec.as_deref(), pid.as_deref()) {
        let _ = std::thread::Builder::new()
            .name("watchdog".into())
            .spawn(move || watch(every, alive, send));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    /// The watchdog is told only while the core goes on, and always once the service ends.
    #[test]
    fn the_watchdog_is_told_while_the_core_goes_on() {
        let (alive, asked) = mpsc::sync_channel(0);
        let (tx, told) = mpsc::channel();
        std::thread::spawn(move || {
            let send = move |s: &str| tx.send(s.to_string()).is_ok();
            watch(Duration::from_millis(1), move || asked.recv().unwrap_or(false), send);
        });
        let wait = Duration::from_secs(10);
        alive.send(true).unwrap();
        assert_eq!(told.recv_timeout(wait).unwrap(), "WATCHDOG=1");
        alive.send(false).unwrap();
        // (asked again: the answer before has been dealt with)
        alive.send(false).unwrap();
        assert!(told.try_recv().is_err());
        ENDS.store(true, Ordering::Relaxed);
        drop(alive);
        assert_eq!(told.recv_timeout(wait).unwrap(), "WATCHDOG=1");
    }
}
