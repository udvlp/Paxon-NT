//! The sysop at the prompt: lets in who knows the password, without the password itself going
//! over the air. The node names five places in it, as FlexNet does, and the answer is to have
//! their characters in a row, anywhere in a line. The question stays the same for everybody
//! until it is answered rightly: nobody can ask for places heard before. Everything on the air can be read by others:
//! the settings may be changed there ([`crate::remote`]), but not the password.

use std::fmt::Write;

use crate::remote::separate;
use crate::{Action, Clock, LinkId, Neighbour, Node, Port};

/// The places asked for.
const PLACES: usize = 5;
/// A password is at least so long, or nobody is let in.
pub const MIN_PASSWORD: usize = 20;
/// The answer is within a line not longer than this: each place in it is a guess.
const MAX_ANSWER: usize = 80;
/// Wrong answers of one station on one port, and how long it is not asked again then.
const MAX_WRONG: u32 = 3;
const LOCKED: u64 = 60 * 60_000;
/// Wrong answers of all stations within that time: calls are free to invent.
const MAX_ALL: u32 = 60;

/// The places in the password a question names.
pub(crate) type Places = [usize; PLACES];

/// The wrong answers of a station.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Wrong {
    count: u32,
    last: u64,
}

impl Wrong {
    pub(crate) fn count(&mut self, now: u64) {
        *self = Wrong { count: self.count + 1, last: now };
    }

    /// The station is not asked again for now.
    pub(crate) fn is_locked(self) -> bool {
        self.count >= MAX_WRONG
    }

    /// They count no more.
    pub(crate) fn is_over(self, now: u64) -> bool {
        now.saturating_sub(self.last) >= LOCKED
    }
}

/// Whether the characters at the `places` of the password stand in a row somewhere in `line`.
pub(crate) fn is_answer(password: &[u8], places: &Places, line: &[u8]) -> bool {
    // (the settings may have changed since)
    let wanted: Option<Vec<u8>> = places.iter().map(|&p| password.get(p).copied()).collect();
    let long = password.len() >= MIN_PASSWORD;
    line.len() <= MAX_ANSWER
        && wanted.is_some_and(|w| {
            // every place of the line is looked at, whatever is there
            let hits = line.windows(PLACES).map(|l| {
                let differ = l.iter().zip(&w).fold(0, |d, (a, b)| d | (a ^ b));
                u32::from(differ == 0)
            });
            hits.fold(0, |all, h| all | h) == 1
        })
        && long
}

impl Node {
    fn random(&mut self) -> u64 {
        // SplitMix64
        self.random = self.random.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.random;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// SYSOP: asks for the password.
    pub(crate) fn ask_password(&mut self, now: Clock, link: LinkId) {
        let len = self.config.sysop_password.len();
        let Some(l) = self.links.get(&link) else { return };
        let (station, own) = ((l.port, l.peer.call().to_string()), l.port == Port::PROGRAM);
        if own {
            if let Some(s) = self.links.get_mut(&link).and_then(|l| l.session()) {
                s.sysop = true;
            }
            return self.say(link, "*** ok\r");
        }
        self.wrong.retain(|_, w| !w.is_over(now.ms));
        let locked = self.wrong.get(&station).is_some_and(|w| w.is_locked())
            || self.wrong.values().map(|w| w.count).sum::<u32>() >= MAX_ALL;
        if len < MIN_PASSWORD || locked {
            return self.say(link, "*** not possible\r");
        }
        let places = match self.challenge {
            Some(p) => p,
            None => self.draw(len),
        };
        self.challenge = Some(places);
        self.ask_places(link, places);
    }

    /// Asks for the characters at the places of a password; the next line is the answer.
    pub(crate) fn ask_places(&mut self, link: LinkId, places: Places) {
        let call = self.config.call().map(|c| c.to_string()).unwrap_or_default();
        let mut s = format!("{call}>");
        for p in places {
            let _ = write!(s, " {}", p + 1);
        }
        s.push('\r');
        self.say(link, &s);
        if let Some(s) = self.links.get_mut(&link).and_then(|l| l.session()) {
            s.asked = Some(places);
            s.login = false;
        }
    }

    /// Different places in a password of `len` characters.
    pub(crate) fn draw(&mut self, len: usize) -> Places {
        let mut all: Vec<usize> = (0..len).collect();
        std::array::from_fn(|_| {
            let i = (self.random() % all.len() as u64) as usize;
            all.swap_remove(i)
        })
    }

    /// The line after the question.
    pub(crate) fn password(&mut self, now: Clock, link: LinkId, places: Places, line: &[u8]) {
        // answered by somebody else meanwhile, who may have been heard
        let current = self.challenge == Some(places);
        let right = current && is_answer(&self.config.sysop_password, &places, line);
        let Some(l) = self.links.get_mut(&link) else { return };
        let (peer, port) = (l.peer, l.port);
        if let Some(s) = l.session() {
            s.sysop = right;
        }
        let station = (port, peer.call().to_string());
        if right {
            self.wrong.remove(&station);
            self.challenge = None;
        } else if current {
            self.wrong.entry(station).or_default().count(now.ms);
        }
        // a wrong one just gets the prompt, as with FlexNet
        self.actions.push(Action::Login { port, peer, right });
        if right {
            self.say(link, "*** ok\r");
        }
    }

    /// KILL: ends a connection by the number USERS has.
    pub(crate) fn kill(&mut self, link: LinkId, args: &[&str]) {
        let id = args.first().and_then(|a| self.by_label(a));
        match id.filter(|&id| id != link) {
            Some(id) => {
                self.end(id, false);
                self.say(link, "*** ok\r");
            }
            None => self.say(link, "*** no such connection\r"),
        }
    }

    /// RESET: sets up the link to a neighbour anew, `RESET port call`.
    pub(crate) fn reset_link(&mut self, now: Clock, link: LinkId, args: &[&str]) {
        let named = || {
            let [port, call] = separate(args)[..] else { return None };
            let port = self.config.by_number(port.parse().ok()?)?.port;
            Some(Neighbour { port, call: ax25::Callsign::parse(call)? })
        };
        let named = named();
        let done = named.is_some_and(|n| self.renew(now, n));
        self.say(link, if done { "*** ok\r" } else { "*** no such link\r" });
    }
}
