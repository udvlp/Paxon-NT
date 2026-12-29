//! The node across a restart of the program. Its whole state goes into a file at the end
//! ([`Node`] is serializable, but for the settings and what is empty between two calls) and goes
//! on from there, as if no time had passed; the core keeps the links.
//!
//! The next version of the program reads what this one has written: a new field of a type in
//! there is `#[serde(default)]`. A state that cannot be read is given up, and the node starts
//! afresh.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use ax25::{Callsign, Reason};

use crate::{Clock, Config, Input, LinkId, Node, Port};

thread_local! {
    /// The ports that have another number now, while [`renumbered`] reads a state.
    static NUMBERS: RefCell<BTreeMap<Port, Port>> = const { RefCell::new(BTreeMap::new()) };
}

/// Reads a state with `read`, in which the ports `numbers` get other numbers, wherever they
/// stand in it: the core counts its ports anew at every start.
pub fn renumbered<T>(numbers: BTreeMap<Port, Port>, read: impl FnOnce() -> T) -> T {
    /// Forgets them again, also if `read` panics.
    struct Forget;
    impl Drop for Forget {
        fn drop(&mut self) {
            NUMBERS.with_borrow_mut(BTreeMap::clear);
        }
    }
    NUMBERS.set(numbers);
    let _forget = Forget;
    read()
}

impl<'de> serde::Deserialize<'de> for Port {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Port, D::Error> {
        let port = Port(u32::deserialize(d)?);
        Ok(NUMBERS.with_borrow(|n| n.get(&port).copied()).unwrap_or(port))
    }
}

impl Node {
    /// Does what is left between the parts of the node: nothing of it is kept.
    pub fn prepare_to_be_kept(&mut self, now: Clock) {
        const ROUNDS: usize = 20;
        self.begin(now);
        for _ in 0..ROUNDS {
            if !self.settle(now) {
                return;
            }
        }
    }

    /// Goes on at `now`, whose `ms` follow those of the end. `links`: those of the core that are
    /// still there; the others have ended. `seed`: as in [`Node::new`].
    pub fn resume(mut self, now: Clock, config: Config, seed: u64, links: &[LinkId]) -> Node {
        self.config = config;
        self.changed = true;
        self.random ^= seed;
        // a shorter password has not all places of the question that is open
        let len = self.config.sysop_password.len();
        self.challenge = self.challenge.filter(|c| c.iter().all(|&p| p < len));
        let kept: BTreeSet<LinkId> = links.iter().chain(&self.circuits).copied().collect();
        for (id, l) in &mut self.links {
            // the core tells it once the link runs again
            if !self.circuits.contains(id) {
                l.room = 0;
            }
        }
        self.begin(now);
        let lost: Vec<LinkId> = self.links.keys().filter(|l| !kept.contains(l)).copied().collect();
        self.call_again(now, &lost);
        self.test_again(now, &lost);
        for link in lost {
            self.happened(now, Input::Down { link, reason: Reason::LinkFailure });
        }
        self.settle(now);
        self
    }

    /// The main call the protocols work with, also before [`Node::resume`].
    pub fn call(&self) -> Option<Callsign> {
        Some(self.flexnet.call()).filter(Callsign::is_valid)
    }

    /// The neighbours on `port` header compression is agreed with ([`crate::Action::Compression`]
    /// has told them before the restart).
    pub fn compression(&self, port: Port) -> Option<Vec<Callsign>> {
        self.compressed.get(&port).map(|c| c.iter().copied().collect())
    }
}
