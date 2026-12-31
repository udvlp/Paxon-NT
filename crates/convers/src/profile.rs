//! What the users have set, for their next visit: the owner keeps it across the end of the
//! program.

use crate::text::{Charset, cut};
use crate::user::{Kept, MAX_WIDTH};
use crate::{Clock, Convers, LinkId, MAX_KEPT, MAX_TEXT, Role, is_name};

/// The answer to `/width`.
pub(crate) fn width_text(width: usize) -> String {
    format!("*** width: {width} columns\r")
}

/// The answer to `/charset`.
pub(crate) fn charset_text(charset: Charset) -> String {
    let names: Vec<&str> = Charset::ALL.iter().map(|(n, _)| *n).collect();
    format!("*** charset: {} (of {})\r", charset.name(), names.join(", "))
}

/// What a station has set, as it is kept.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    /// The callsign without SSID, in lower case.
    pub call: String,
    /// The text about itself (`/personal`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub personal: String,
    #[serde(default = "width")]
    pub width: usize,
    /// As `/charset` names it.
    #[serde(default = "charset")]
    pub charset: String,
    /// Shows who comes and goes.
    #[serde(default = "verbose")]
    pub verbose: bool,
    /// The last visit (s since 1970).
    #[serde(default)]
    pub seen: i64,
}

fn width() -> usize {
    Kept::default().width
}

fn charset() -> String {
    Charset::default().name().into()
}

fn verbose() -> bool {
    Kept::default().verbose
}

/// Another visit is noted if the last one noted was so long ago (s).
const DAY: i64 = 86_400;

impl Convers {
    /// What the stations have set, if it has changed since the last time.
    pub fn take_profiles(&mut self) -> Option<Vec<Profile>> {
        std::mem::take(&mut self.kept_changed).then(|| self.profiles())
    }

    /// Whether [`Convers::take_profiles`] has something.
    pub fn profiles_changed(&self) -> bool {
        self.kept_changed
    }

    fn profiles(&self) -> Vec<Profile> {
        let profile = |(call, k): (&String, &Kept)| Profile {
            call: call.clone(),
            personal: k.personal.clone(),
            width: k.width,
            charset: k.charset.name().into(),
            verbose: k.verbose,
            seen: k.seen,
        };
        self.kept.iter().map(profile).collect()
    }

    /// Takes over what was kept. What is known here is newer.
    pub fn restore_profiles(&mut self, now: Clock, profiles: Vec<Profile>) {
        self.begin(now);
        let file = profiles.clone();
        for p in profiles {
            let call = p.call.to_ascii_lowercase();
            if !is_name(&call) || self.kept.contains_key(&call) || self.kept.len() >= MAX_KEPT {
                continue;
            }
            let text = |c: &char| !c.is_control() && u32::from(*c) <= 0xFF;
            let personal: String = p.personal.chars().filter(text).collect();
            let kept = Kept {
                personal: cut(&personal, MAX_TEXT).into(),
                width: p.width.min(MAX_WIDTH),
                charset: Charset::find(&p.charset).unwrap_or_default(),
                verbose: p.verbose,
                seen: p.seen,
            };
            self.kept.insert(call, kept);
        }
        // the versions before kept what the users have set only when they left
        for (link, u) in self.users.iter().filter(|(_, u)| u.via.is_none()) {
            if let Some(Role::User(t)) = self.links.get(link)
                && !t.set.sets_as(&Kept::default())
            {
                let set = || Kept { seen: now.unix, ..t.set.clone() };
                self.kept.entry(u.name.clone()).or_insert_with(set);
            }
        }
        self.kept_changed |= self.profiles() != file;
    }

    /// What the station `name` has set: of a login here, or kept from the last visit.
    fn set_of(&self, name: &str) -> Kept {
        let here = self.users.iter().filter(|(_, u)| u.via.is_none() && u.name == name);
        let mut here = here.filter_map(|(link, _)| match self.links.get(link) {
            Some(Role::User(t)) => Some(t.set.clone()),
            _ => None,
        });
        here.next().or_else(|| self.kept.get(name).cloned()).unwrap_or_default()
    }

    /// Sets it for the station `name`, logged in here or not.
    fn set_for(&mut self, now: Clock, name: &str, set: Kept) {
        let here = self.users.iter().filter(|(_, u)| u.via.is_none() && u.name == name);
        for link in here.map(|(link, _)| *link).collect::<Vec<_>>() {
            if let Some(Role::User(t)) = self.links.get_mut(&link) {
                t.set = Kept {
                    personal: t.set.personal.clone(),
                    verbose: t.set.verbose,
                    ..set.clone()
                };
            }
        }
        self.keep(now, name, set);
    }

    /// `/width [n]` for a station that need not be in the convers (`call`: without SSID): sets
    /// the columns of its screen if `value` is a number, and says what they are.
    pub fn width(&mut self, now: Clock, call: &str, value: &str) -> String {
        let name = call.to_ascii_lowercase();
        let mut set = self.set_of(&name);
        if let Some(n) = value.parse::<usize>().ok().filter(|n| *n <= MAX_WIDTH) {
            set.width = n;
            self.set_for(now, &name, set.clone());
        }
        width_text(set.width)
    }

    /// `/charset [name]` likewise.
    pub fn charset(&mut self, now: Clock, call: &str, value: &str) -> String {
        let name = call.to_ascii_lowercase();
        let mut set = self.set_of(&name);
        if let Some(c) = Charset::find(value) {
            set.charset = c;
            self.set_for(now, &name, set.clone());
        }
        charset_text(set.charset)
    }

    /// The columns of the screen of a station, 0: it wants no line broken.
    pub fn columns(&self, call: &str) -> usize {
        self.set_of(&call.to_ascii_lowercase()).width
    }

    /// A line of the station `from` in the characters of the station `to`.
    pub fn recode(&self, from: &str, to: &str, line: &[u8]) -> Vec<u8> {
        let from = self.set_of(&from.to_ascii_lowercase()).charset;
        let to = self.set_of(&to.to_ascii_lowercase()).charset;
        if from == to { line.to_vec() } else { to.write(&from.read(line)) }
    }

    /// Keeps what the user on `link` has set.
    pub(crate) fn keep_of(&mut self, now: Clock, link: LinkId) {
        let (Some(Role::User(t)), Some(u)) = (self.links.get(&link), self.users.get(&link)) else {
            return;
        };
        let (name, set) = (u.name.clone(), t.set.clone());
        self.keep(now, &name, set);
    }

    /// Keeps what the station `name` has set; nothing if it is as for everybody. With too many
    /// the one that has been away longest is forgotten.
    pub(crate) fn keep(&mut self, now: Clock, name: &str, set: Kept) {
        if set.sets_as(&Kept::default()) {
            self.kept_changed |= self.kept.remove(name).is_some();
            return;
        }
        if self.kept.get(name).is_some_and(|k| k.sets_as(&set)) {
            return;
        }
        if self.kept.len() >= MAX_KEPT && !self.kept.contains_key(name) {
            let oldest = self.kept.iter().min_by_key(|(_, k)| k.seen).map(|(n, _)| n.clone());
            if let Some(oldest) = oldest {
                self.kept.remove(&oldest);
            }
        }
        self.kept.insert(name.into(), Kept { seen: now.unix, ..set });
        self.kept_changed = true;
    }

    /// The station `name` has been here.
    pub(crate) fn visited(&mut self, now: Clock, name: &str) {
        if let Some(k) = self.kept.get_mut(name).filter(|k| now.unix >= k.seen.saturating_add(DAY))
        {
            k.seen = now.unix;
            self.kept_changed = true;
        }
    }
}
