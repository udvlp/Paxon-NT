//! What would shut this window out of the core on another computer it works with: asked before
//! it is done in Reachable from other computers (`remote_dlg`). The way it came (the core's
//! address or its relay) changed or switched off, the core ending with its last window, the
//! core stopped, the window's own key blocked or made anew.

use std::net::SocketAddr;

use i18n::form::remote_access as t;
use i18n::tr;
use paxon_link::clients::same_name;
use paxon_link::transport::listen_address;
use widgets::widget::DialogResult;
use widgets::window::Context;

use super::App;
use super::ui::Button;
use crate::Forms;
use crate::link::CoreChoice;

/// Where other computers reach the core: `general.listen` and `general.relay`.
#[derive(Clone, Copy)]
pub(super) struct Access<'a> {
    pub(super) listen: &'a str,
    pub(super) relay: &'a str,
}

/// Whether a core that listened at `old` is reached as before when it listens at `new`: the
/// same address, or every network at the same port.
fn still_listens(old: &str, new: &str) -> bool {
    let (old, new) = (listen_address(old), listen_address(new));
    if old == new {
        return true;
    }
    match (old.parse::<SocketAddr>(), new.parse::<SocketAddr>()) {
        (Ok(SocketAddr::V4(o)), Ok(SocketAddr::V4(n))) => {
            n.ip().is_unspecified() && o.port() == n.port()
        }
        _ => false,
    }
}

/// Whether two addresses of a relay are the same.
fn same_relay(a: &str, b: &str) -> bool {
    a.trim().trim_end_matches('/').eq_ignore_ascii_case(b.trim().trim_end_matches('/'))
}

/// Whether the window that reaches the core as `choice` says, now through the relay
/// (`by_relay`) or at the core's address, loses its way there when the core's access changes
/// from `before` to `after`; `online`: the core is logged in at its relay.
pub(super) fn cuts(
    choice: &CoreChoice,
    by_relay: bool,
    online: bool,
    before: Access,
    after: Access,
) -> bool {
    let relay_stays = same_relay(before.relay, after.relay);
    if by_relay {
        // (the address was tried first: there is no way there)
        return !relay_stays;
    }
    // (nothing listened for others: the way there, a tunnel, does not hang on the setting)
    if before.listen.trim().is_empty() || still_listens(before.listen, after.listen) {
        return false;
    }
    let through_relay = online
        && relay_stays
        && !choice.relay.trim().is_empty()
        && same_relay(&choice.relay, after.relay);
    !through_relay
}

impl App {
    /// Whether changing the core's access from what the settings say to `after` takes this
    /// window its way to the core on another computer.
    pub(super) fn cuts_own_way(&self, online: bool, after: Access) -> bool {
        let Some(link) = self.core.link_state().filter(|l| !l.local) else { return false };
        let choice = self
            .core_now()
            .unwrap_or_else(|| CoreChoice { address: link.address, ..Default::default() });
        // (not connected: at its address if it has one, as the link tries it)
        let by_relay = self.core.through_relay().unwrap_or(choice.address.is_empty());
        let g = &self.config.general;
        cuts(&choice, by_relay, online, Access { listen: &g.listen, relay: &g.relay }, after)
    }

    /// Whether `name` is the key this window works with on another computer.
    pub(super) fn is_own_key(&self, name: &str) -> bool {
        self.core_now().is_some_and(|c| same_name(&c.name, name))
    }

    /// Asks before something shuts this window out: `text` says what, `then` does it.
    pub(super) fn ask_cut(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        text: &str,
        then: impl FnOnce(&mut App, &mut Context) + 'static,
    ) {
        let answer = move |app: &mut App, _: &Forms, cx: &mut Context, result| {
            if result == DialogResult::Yes {
                then(app, cx);
            }
        };
        self.ask(forms, cx, "Paxon", text, &[Button::Yes, Button::No], answer);
    }
}

/// The question before a change of the access or of how the core on `name` runs: `way`, the
/// window loses its way there; `run`, the core ends with its last window. None: nothing to ask.
pub(super) fn question(name: &str, way: bool, run: bool) -> Option<String> {
    let mut parts = Vec::new();
    if way {
        parts.push(tr!(t::CUT_WAY, name));
    }
    if run {
        parts.push(tr!(t::CUT_RUN, name));
    }
    if parts.is_empty() {
        return None;
    }
    parts.push(t::CUT_ASK.text().to_string());
    Some(parts.join("\r\r"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELAY: &str = "wss://relay.example.org";

    fn access<'a>(listen: &'a str, relay: &'a str) -> Access<'a> {
        Access { listen, relay }
    }

    #[test]
    fn a_window_at_the_address_is_cut_off_with_it() {
        let direct = CoreChoice { address: "pi:7040".into(), ..Default::default() };
        let cut = |after: Access| cuts(&direct, false, true, access("0.0.0.0", RELAY), after);
        assert!(cut(access("", RELAY)));
        assert!(cut(access("0.0.0.0:9000", RELAY)));
        assert!(cut(access("192.168.0.34", RELAY)), "perhaps not where the window comes");
        // the same address with its port, the relay
        assert!(!cut(access("0.0.0.0:7040", RELAY)));
        assert!(!cut(access("0.0.0.0", "")));
        // from one network to all of them, and through a tunnel
        let from = |before, after| cuts(&direct, false, false, before, after);
        assert!(!from(access("192.168.0.34", ""), access("0.0.0.0", "")));
        assert!(from(access("192.168.0.34:9000", ""), access("0.0.0.0", "")));
        assert!(!from(access("", ""), access("0.0.0.0", "")));
    }

    #[test]
    fn the_relay_is_another_way_while_the_core_is_there() {
        let both = CoreChoice {
            address: "pi:7040".into(),
            relay: format!("{RELAY}/"),
            ..Default::default()
        };
        let off =
            |online, relay| cuts(&both, false, online, access("0.0.0.0", RELAY), access("", relay));
        assert!(!off(true, RELAY));
        assert!(off(false, RELAY), "not logged in");
        assert!(off(true, ""), "switched off too");
        assert!(off(true, "wss://other.example.org"));
    }

    #[test]
    fn a_window_through_the_relay_is_cut_off_with_it() {
        let choice = CoreChoice { relay: RELAY.into(), ..Default::default() };
        let cut = |after: Access| cuts(&choice, true, true, access("0.0.0.0", RELAY), after);
        assert!(cut(access("0.0.0.0", "")));
        assert!(cut(access("0.0.0.0", "wss://other.example.org")));
        assert!(!cut(access("", RELAY)));
    }
}
