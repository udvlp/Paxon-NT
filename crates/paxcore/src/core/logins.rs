//! Ports whose stations log in at the prompt of PaxNet (the user access over AXUDP with
//! [`config::AxudpUsersSettings::login`]). The device knows who is logged in, as it knows the
//! addresses; the node asks for the passwords and keeps to it; here stands what lets nothing of
//! the others through but what is for the prompt.

use ax25::{Callsign, Frame, FrameKind};
use config::DeviceKind;
use node::{Input as NodeInput, User};

use super::Core;
use crate::ids::PortId;
use crate::text;

/// Who may log in on a port of this kind; None: nobody has to.
fn users(kind: &DeviceKind) -> Option<Vec<User>> {
    let DeviceKind::AxudpUsers(a) = kind else { return None };
    let user = |(call, password): (String, &str)| User { call, password: text::encode(password) };
    a.login.then(|| a.registered().map(user).collect())
}

impl Core {
    /// [`node::PortConfig::login`] of the port.
    pub(super) fn login_users(&self, port: PortId) -> Option<Vec<User>> {
        self.kinds.get(&port).and_then(users)
    }

    /// The callsign of a line of those who may log in that nobody can read, without the rest: a
    /// password may stand there.
    pub(super) fn bad_user_line(&self) -> Option<String> {
        let access = self.kinds.values().find_map(|k| match k {
            DeviceKind::AxudpUsers(a) if a.login => a.bad_lines().next(),
            _ => None,
        });
        access.map(|(_, call)| format!("{call} ..."))
    }

    /// Whether a frame from the port goes on to layer 2. Of a station that is not logged in only
    /// what it needs for a connection with the node: nothing that is to be repeated, nothing for
    /// the calls of the program, no UI and TEST frames.
    pub(super) fn lets_in(&self, port: PortId, frame: &[u8]) -> bool {
        let Some(DeviceKind::AxudpUsers(a)) = self.kinds.get(&port) else { return true };
        if !a.login {
            return true;
        }
        let Some(f) = Frame::decode(frame) else { return false };
        let sender = f.via.iter().rev().find(|d| d.repeated).map_or(f.src, |d| d.call);
        let open = self.ports.iter().any(|p| p.no == port && p.logins.contains(&sender));
        let of_node =
            |c: Callsign| self.node.as_ref().is_some_and(|h| h.node().config().calls.contains(&c));
        let link = !matches!(f.kind(), FrameKind::UI | FrameKind::TEST | FrameKind::XID);
        open || f.via.is_empty() && link && of_node(f.dest)
    }

    /// The station is logged in on the port, or is no more.
    pub(super) fn login_told(&mut self, port: PortId, call: Callsign, on: bool) {
        let Some(p) = self.ports.iter_mut().find(|p| p.no == port) else { return };
        if on {
            p.logins.insert(call);
        } else {
            p.logins.remove(&call);
        }
        self.tell_logins(port);
    }

    /// The node has logged the station in, or its callsign may no longer be.
    pub(super) fn set_login(&mut self, port: PortId, call: Callsign, on: bool) {
        let Some(p) = self.ports.iter_mut().find(|p| p.no == port) else { return };
        if on {
            p.logins.insert(call);
        } else {
            p.logins.retain(|c| c.call() != call.call());
        }
        if let Some(t) = p.frame().and_then(|f| f.transport.as_mut()) {
            t.set_login(call, on);
        }
        if !on {
            self.tell_logins(port);
        }
    }

    /// Tells the node who is logged in on the port.
    fn tell_logins(&mut self, port: PortId) {
        let now = self.clock();
        let Core { ports, node: Some(h), .. } = self else { return };
        if let Some(p) = ports.iter().find(|p| p.no == port) {
            let calls = p.logins.clone();
            h.input(now, NodeInput::Logins { port: node::Port(port.0), calls });
        }
    }

    /// ... on all ports on which stations log in, as the node has other settings.
    pub(super) fn tell_all_logins(&mut self) {
        let ports: Vec<PortId> = self.ports.iter().map(|p| p.no).collect();
        for port in ports {
            if self.kinds.get(&port).and_then(users).is_some() {
                self.tell_logins(port);
            }
        }
    }
}
