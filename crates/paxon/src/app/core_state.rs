//! How the core the window works with runs (not in Paxon 3): the core tells it when the
//! window connects and whenever it changes ([`paxcore::Event::CoreState`]); the core switcher
//! shows it as its hint and as the head of its list: the core's name and version, whether it
//! runs as a service, in the background or with the window, since when, how many windows
//! work with it, how other computers reach it and its relay. An older core does not tell it:
//! then the name and the version only.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use paxcore::{CoreRun, Reach, RelayInfo};
use widgets::window::Context;

use super::App;
use crate::forms::main::id as main_win;
use i18n::main as t;

/// How often the window looks whether the time since the core started reads otherwise.
const TICK: Duration = Duration::from_secs(20);

/// How the core runs, as it told it last.
#[derive(Clone, Debug)]
pub(super) struct CoreState {
    /// When it was told.
    pub(super) at: Instant,
    pub(super) run: CoreRun,
    /// How long the core had been running then, in seconds.
    pub(super) up: u64,
    pub(super) clients: u32,
    pub(super) reach: Option<Reach>,
    pub(super) relay: Option<RelayInfo>,
}

/// The state the window shows, and what wakes it to show the time anew.
#[derive(Default)]
pub(super) struct Told {
    pub(super) state: Option<CoreState>,
    /// The time since the core started as the switcher shows it.
    pub(super) since: String,
    ticker: Option<Arc<AtomicBool>>,
}

impl Drop for Told {
    fn drop(&mut self) {
        if let Some(stop) = self.ticker.take() {
            stop.store(true, Ordering::SeqCst);
        }
    }
}

/// "seit 3 Tagen": the time `secs` the core has been running, in minutes up to an hour, in
/// hours up to two days, then in days.
pub(super) fn since(secs: u64) -> String {
    let (one, many, n) = match secs {
        s if s < 3600 => (t::STATE_UP_MINUTE, t::STATE_UP_MINUTES, (s / 60).max(1)),
        s if s < 48 * 3600 => (t::STATE_UP_HOUR, t::STATE_UP_HOURS, s / 3600),
        s => (t::STATE_UP_DAY, t::STATE_UP_DAYS, s / 86_400),
    };
    if n == 1 { one.text().to_string() } else { i18n::format(many.text(), &[i18n::Arg::from(n)]) }
}

/// How other computers reach the core.
fn reach_text(r: &Reach) -> String {
    if r.listen.is_empty() && !r.fixed {
        t::STATE_HERE_ONLY.text().to_string()
    } else if !r.listening {
        t::STATE_NETWORK_NOT_YET.text().to_string()
    } else if r.addresses.is_empty() {
        i18n::tr!(t::STATE_NETWORK_PORT, r.port)
    } else {
        i18n::tr!(t::STATE_NETWORK, &r.addresses.join(", "), r.port)
    }
}

/// How the core runs, since when and with how many windows, as it told it in `s`: "läuft als
/// Dienst · seit 3 Tagen · 2 Fenster".
pub(super) fn run_line(s: &CoreState, now: Instant) -> String {
    let run = match s.run {
        CoreRun::Window => t::STATE_WINDOW,
        CoreRun::Background => t::STATE_BACKGROUND,
        CoreRun::Service => t::STATE_SERVICE,
    };
    let up = s.up + now.saturating_duration_since(s.at).as_secs();
    let windows = match s.clients {
        1 => t::STATE_WINDOW_ONE.text().to_string(),
        n => i18n::tr!(t::STATE_WINDOWS, n),
    };
    format!("{} · {} · {windows}", run.text(), since(up))
}

/// The lines of the overview of the core `name` of the version `program` (empty: not known):
/// its name and version; how it runs, since when, its windows; how others reach it and its
/// relay. Without a connection: that, instead of how it runs.
pub(super) fn lines(
    name: &str,
    program: &str,
    connected: bool,
    state: Option<&CoreState>,
    now: Instant,
) -> Vec<String> {
    let mut head = name.to_string();
    if !program.is_empty() {
        head = format!("{head} · Paxon NT {program}");
    }
    let mut lines = vec![head];
    if !connected {
        lines.push(t::STATE_LOST.text().to_string());
        return lines;
    }
    let Some(s) = state else { return lines };
    lines.push(run_line(s, now));
    let mut far = s.reach.as_ref().map(reach_text).into_iter().collect::<Vec<_>>();
    if let Some(r) = &s.relay {
        far.push(
            if r.online { t::STATE_RELAY_ONLINE } else { t::STATE_RELAY_OFFLINE }.text().into(),
        );
    }
    if !far.is_empty() {
        lines.push(far.join(" · "));
    }
    lines
}

impl App {
    /// The core told how it runs.
    pub(super) fn core_state_told(&mut self, cx: &mut Context, state: CoreState) {
        let told = &mut self.ui.core_state;
        told.since = since(state.up);
        told.state = Some(state);
        if told.ticker.is_none() {
            let stop = Arc::new(AtomicBool::new(false));
            let (wake, flag) = (self.wake.clone(), stop.clone());
            let ticks = move || {
                while !flag.load(Ordering::SeqCst) {
                    std::thread::sleep(TICK);
                    wake();
                }
            };
            if std::thread::Builder::new().name("core state".into()).spawn(ticks).is_ok() {
                told.ticker = Some(stop);
            }
        }
        self.show_core_state(cx);
    }

    /// At each wake: the switcher anew when the time since the core started reads otherwise.
    pub(super) fn core_state_wake(&mut self, cx: &mut Context) {
        let told = &self.ui.core_state;
        let Some(s) = &told.state else { return };
        let now = since(s.up + s.at.elapsed().as_secs());
        if now != told.since {
            self.ui.core_state.since = now;
            self.show_core_state(cx);
        }
    }

    /// The link changed: what a core told before counts no longer once the window works with
    /// another one or has lost it (a core tells it anew when the window connects).
    pub(super) fn core_state_link(&mut self, old: Option<&paxcore::LinkState>) {
        let new = self.link.as_ref();
        let same = |a: &paxcore::LinkState, b: &paxcore::LinkState| {
            a.address == b.address && a.local == b.local
        };
        let kept = match (old, new) {
            (Some(o), Some(n)) => n.connected && same(o, n),
            _ => false,
        };
        if !kept {
            self.ui.core_state.state = None;
        }
    }

    fn show_core_state(&mut self, cx: &mut Context) {
        if let Some(main) = cx.find(main_win::FORM)
            && let Some(root) = cx.get(main)
        {
            self.show_core_switcher(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_since_the_core_started_reads_in_minutes_hours_or_days() {
        assert_eq!(since(0), "seit 1 Minute");
        assert_eq!(since(150), "seit 2 Minuten");
        assert_eq!(since(3600), "seit 1 Stunde");
        assert_eq!(since(47 * 3600), "seit 47 Stunden");
        assert_eq!(since(3 * 86_400 + 5), "seit 3 Tagen");
    }

    #[test]
    fn the_overview_names_how_the_core_runs() {
        let now = Instant::now();
        let state = CoreState {
            at: now,
            run: CoreRun::Service,
            up: 3 * 86_400,
            clients: 2,
            reach: Some(Reach {
                listen: "0.0.0.0:7040".into(),
                listening: true,
                addresses: vec!["192.168.0.34".into()],
                port: 7040,
                ..Default::default()
            }),
            relay: Some(RelayInfo {
                url: "wss://relay.paxon.app".into(),
                online: true,
                ..Default::default()
            }),
        };
        assert_eq!(
            lines("Shack", "4.0.4040", true, Some(&state), now),
            [
                "Shack · Paxon NT 4.0.4040",
                "läuft als Dienst · seit 3 Tagen · 2 Fenster",
                "im Netz unter 192.168.0.34, Port 7040 · beim Relay angemeldet",
            ]
        );
        let alone = CoreState {
            run: CoreRun::Window,
            up: 60,
            clients: 1,
            reach: Some(Reach::default()),
            relay: None,
            ..state.clone()
        };
        assert_eq!(
            lines("XPS17", "4.0.4040", true, Some(&alone), now + Duration::from_secs(120)),
            [
                "XPS17 · Paxon NT 4.0.4040",
                "endet mit dem letzten Fenster · seit 3 Minuten · 1 Fenster",
                "nur von diesem Rechner erreichbar",
            ]
        );
        // an older core tells nothing of it; one not reached, that
        assert_eq!(lines("Pi", "4.0.4037", true, None, now), ["Pi · Paxon NT 4.0.4037"]);
        assert_eq!(lines("Pi", "", false, Some(&state), now), ["Pi", "nicht verbunden"]);
    }
}
