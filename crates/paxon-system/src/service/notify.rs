//! systemd's notification (`sd_notify`) over the datagram socket `NOTIFY_SOCKET`, without
//! libsystemd: `READY=1` once the core listens, `WATCHDOG=1` at half of `WATCHDOG_USEC`,
//! `STOPPING=1` at the end.

use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram};
use std::time::Duration;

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

pub fn ready() {
    if !send("READY=1\nSTATUS=listening") {
        return;
    }
    let usec = std::env::var("WATCHDOG_USEC").ok();
    let pid = std::env::var("WATCHDOG_PID").ok();
    if let Some(every) = watchdog_interval(usec.as_deref(), pid.as_deref()) {
        let _ = std::thread::Builder::new().name("watchdog".into()).spawn(move || {
            loop {
                std::thread::sleep(every);
                send("WATCHDOG=1");
            }
        });
    }
}
