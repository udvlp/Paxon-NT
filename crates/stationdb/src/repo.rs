//! The stations in memory and the queries the rest of Paxon makes. Nothing here knows of a
//! file; [`StationDatabase`](crate::StationDatabase) keeps a repository with its file.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::model::{
    Entry, IncomingConnect, PasswordKind, PasswordMethod, SoundEvent, SoundSetting, StationType,
    TextKind, TextSetting, call_key, normalize_call, strip_ssid,
};

/// Errors of `add`.
#[derive(Debug, PartialEq, Eq)]
pub enum AddError {
    /// No valid callsign ([`call_key`]).
    Invalid,
    /// The station exists; it is not overwritten.
    Exists,
}

/// Answer of the remote command `//name`.
#[derive(Debug, PartialEq, Eq)]
pub enum NameReply {
    /// Name known or just stored.
    Hello(String),
    /// No name given and none known.
    Unknown,
    /// Name could not be stored.
    Error,
}

/// Two entries that are one station once their callsigns are normalized (`DB0ABC-$F` of the
/// old program and `DB0ABC-15`, `-03` and `-3`, `--0` and `-0`): `merged` went into `kept`
/// ([`Repository::from_entries_merged`]). The callsigns as the entries had them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergedStation {
    pub kept: String,
    pub merged: String,
}

impl std::fmt::Display for MergedStation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} merged into {}", self.merged, self.kept)
    }
}

/// Maximum length of a name set by remote command.
pub const MAX_REMOTE_NAME: usize = 30;

/// All stations, by callsign.
#[derive(Debug, Default)]
pub struct Repository {
    /// By normalized callsign.
    stations: BTreeMap<String, Entry>,
    /// Counts the changes: whoever keeps a copy elsewhere (the file) sees by it whether the
    /// copy is still the newest state.
    revision: u64,
    /// The stations changed since [`take_changes`](Self::take_changes), by normalized
    /// callsign: whoever keeps a copy of single stations elsewhere (the program's windows)
    /// learns them from here.
    changed: BTreeSet<String>,
}

impl Repository {
    /// No stations.
    pub fn new() -> Repository {
        Repository::default()
    }

    /// The stations of `entries` (e.g. an import); entries that are one station are merged,
    /// entries without a valid callsign left out ([`from_entries_merged`](Self::from_entries_merged)).
    pub fn from_entries(entries: impl IntoIterator<Item = Entry>) -> Repository {
        Repository::from_entries_merged(entries).0
    }

    /// The stations of `entries`, by their normalized callsign ([`call_key`]), the entries
    /// that were merged because they are one station then, and the callsigns of the entries
    /// left out because they are no valid callsign (an entry without a callsign is passed over
    /// without a word).
    ///
    /// Of two such entries the one whose callsign is written as Paxon NT writes it (stored or
    /// edited by Paxon NT) is kept over one in the form of the old program (`-$F`, `-03`,
    /// `--0`); of two alike the later one. The other one fills in what the kept one does not
    /// have ([`Entry::fill_from`]), so that only a value both have is lost (the entries have
    /// no date that would tell which one is newer).
    pub fn from_entries_merged(
        entries: impl IntoIterator<Item = Entry>,
    ) -> (Repository, Vec<MergedStation>, Vec<String>) {
        let mut repo = Repository::new();
        let mut merged = Vec::new();
        let mut rejected = Vec::new();
        // the callsign the entry of each station had, and whether it was normalized
        let mut written: BTreeMap<String, (String, bool)> = BTreeMap::new();
        for mut e in entries {
            let Some(call) = call_key(&e.call) else {
                if !normalize_call(&e.call).is_empty() {
                    rejected.push(e.call.clone());
                }
                continue;
            };
            let original = std::mem::replace(&mut e.call, call.clone());
            let canonical = original.trim().to_uppercase() == call;
            let Some(old) = repo.stations.get_mut(&call) else {
                repo.stations.insert(call.clone(), e);
                written.insert(call, (original, canonical));
                continue;
            };
            let (old_call, old_canonical) = written.get(&call).cloned().unwrap_or_default();
            if canonical >= old_canonical {
                let previous = std::mem::replace(old, e);
                old.fill_from(previous);
                merged.push(MergedStation { kept: original.clone(), merged: old_call });
                written.insert(call, (original, canonical));
            } else {
                old.fill_from(e);
                merged.push(MergedStation { kept: old_call, merged: original });
            }
        }
        (repo, merged, rejected)
    }

    /// The number of changes made so far. Every change raises it, as does every call that
    /// hands out a station for changes ([`get_mut`](Self::get_mut),
    /// [`get_or_add`](Self::get_or_add)).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// A change of the station `call` (normalized).
    fn touch(&mut self, call: &str) {
        self.revision += 1;
        self.changed.insert(call.to_string());
    }

    /// The stations changed since the last call, by callsign: the station as it is now, None
    /// if it has been deleted. A station handed out for changes counts as changed.
    pub fn take_changes(&mut self) -> Vec<(String, Option<Entry>)> {
        std::mem::take(&mut self.changed)
            .into_iter()
            .map(|call| {
                let entry = self.stations.get(&call).cloned();
                (call, entry)
            })
            .collect()
    }

    /// Puts `entry` in place of the station with its callsign, or adds it. It counts as a
    /// change only if the station differs afterwards. False: the callsign is no valid one.
    pub fn put(&mut self, mut entry: Entry) -> bool {
        let Some(call) = call_key(&entry.call) else {
            return false;
        };
        entry.call = call.clone();
        if self.stations.get(&call) != Some(&entry) {
            self.stations.insert(call.clone(), entry);
            self.touch(&call);
        }
        true
    }

    pub fn len(&self) -> usize {
        self.stations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.stations.is_empty()
    }

    /// The station with exactly this callsign (`Open (Call)`).
    pub fn get(&self, call: &str) -> Option<&Entry> {
        self.stations.get(&normalize_call(call))
    }

    /// The station for changes; counts as a change, whether or not the caller changes anything
    /// (the whole file is written then). Prefer [`update`](Self::update).
    pub fn get_mut(&mut self, call: &str) -> Option<&mut Entry> {
        let call = normalize_call(call);
        if !self.stations.contains_key(&call) {
            return None;
        }
        self.touch(&call);
        self.stations.get_mut(&call)
    }

    /// Lets `f` change the station and gives its result, `None` if there is no such station.
    /// It counts as a change only if the station differs afterwards. The callsign is the key
    /// and is not to be changed here (see [`rename`](Self::rename)).
    pub fn update<R>(&mut self, call: &str, f: impl FnOnce(&mut Entry) -> R) -> Option<R> {
        let call = normalize_call(call);
        let e = self.stations.get_mut(&call)?;
        let before = e.clone();
        let r = f(e);
        if *e != before {
            self.touch(&call);
        }
        Some(r)
    }

    /// Callsign of the entry that stands for `call`: without
    /// SSID `CALL-0` first, then `CALL`; with SSID the exact entry, then the entry without SSID
    /// only if `try_without_ssid`.
    pub fn resolve(&self, call: &str, try_without_ssid: bool) -> Option<String> {
        let call = normalize_call(call);
        let has_ssid = call.contains('-');
        let first = if has_ssid { call.clone() } else { format!("{call}-0") };
        if self.stations.contains_key(&first) {
            return Some(first);
        }
        let base = strip_ssid(&first).to_string();
        if (try_without_ssid || !has_ssid) && self.stations.contains_key(&base) {
            return Some(base);
        }
        None
    }

    /// The entry that stands for `call`, see [`resolve`](Self::resolve).
    pub fn lookup(&self, call: &str, try_without_ssid: bool) -> Option<&Entry> {
        self.resolve(call, try_without_ssid).and_then(|c| self.stations.get(&c))
    }

    /// Creates a station; an existing one is not overwritten.
    pub fn add(&mut self, call: &str) -> Result<&mut Entry, AddError> {
        let call = call_key(call).ok_or(AddError::Invalid)?;
        if self.stations.contains_key(&call) {
            return Err(AddError::Exists);
        }
        self.touch(&call);
        Ok(self.stations.entry(call.clone()).or_insert_with(|| Entry::new(&call)))
    }

    /// The station, created if missing; None if `call` is no valid callsign.
    pub fn get_or_add(&mut self, call: &str) -> Option<&mut Entry> {
        let call = call_key(call)?;
        self.touch(&call);
        Some(self.stations.entry(call.clone()).or_insert_with(|| Entry::new(&call)))
    }

    /// Removes a station; `true` if it existed.
    pub fn delete(&mut self, call: &str) -> bool {
        let call = normalize_call(call);
        let removed = self.stations.remove(&call).is_some();
        if removed {
            self.touch(&call);
        }
        removed
    }

    /// Gives a station a new callsign; fails if it does not exist, the new one does or is no
    /// valid callsign.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let old = normalize_call(old);
        let Some(new) = call_key(new) else {
            return false;
        };
        if self.stations.contains_key(&new) {
            return false;
        }
        match self.stations.remove(&old) {
            Some(mut e) => {
                e.call = new.clone();
                self.stations.insert(new.clone(), e);
                // one change, of two stations
                self.touch(&old);
                self.changed.insert(new);
                true
            }
            None => false,
        }
    }

    /// All stations in [`compare_calls`] order.
    pub fn sorted(&self) -> Vec<&Entry> {
        let mut list: Vec<&Entry> = self.stations.values().collect();
        // the key of each callsign is built once, not at every comparison
        list.sort_by_cached_key(|e| (sort_key(&e.call), e.call.clone()));
        list
    }

    /// All callsigns in [`compare_calls`] order (the list of the dialog).
    pub fn calls(&self) -> Vec<String> {
        self.sorted().into_iter().map(|e| e.call.clone()).collect()
    }

    /// Stations whose callsign, name or notes contain `query` (case-insensitive), sorted.
    /// An empty query gives all.
    pub fn filter(&self, query: &str) -> Vec<&Entry> {
        let q = query.trim().to_lowercase();
        self.sorted()
            .into_iter()
            .filter(|e| {
                q.is_empty()
                    || e.call.to_lowercase().contains(&q)
                    || e.name.to_lowercase().contains(&q)
                    || e.notes.to_lowercase().contains(&q)
            })
            .collect()
    }

    // ---- Queries of the rest of Paxon ----

    /// Callsign and name for the hint over a callsign in the console.
    pub fn hint(&self, call: &str) -> Option<(&str, &str)> {
        self.lookup(call, true).map(|e| (e.call.as_str(), e.name.as_str()))
    }

    /// Name of the station of a connection, empty if unknown (channel button hint).
    pub fn name(&self, call: &str) -> &str {
        self.lookup(call, true).map_or("", |e| e.name.as_str())
    }

    /// Station type set in the database; `None` for "automatic" or no entry. Only the entry of
    /// the call with this SSID counts: behind other SSIDs are often other services (the
    /// mailbox DB0XYZ-8 of the digipeater DB0XYZ), recognised by their connect text. SSID 0 is
    /// the call without SSID (`CALL-0` first, then `CALL`).
    pub fn station_type(&self, call: &str) -> Option<StationType> {
        let call = normalize_call(call);
        let call = call.strip_suffix("-0").unwrap_or(&call);
        self.lookup(call, false).and_then(|e| e.station_type.known())
    }

    /// Handling of an incoming connect from `call`; `global` is the setting of the program.
    pub fn incoming_connect(&self, call: &str, global: IncomingConnect) -> IncomingConnect {
        self.lookup(call, true).and_then(|e| e.incoming_connect).unwrap_or(global)
    }

    /// Password for the login at `station_call` with own call `my_call` (its SSID is dropped);
    /// empty if none (password prompts, DieBox, `//sys`).
    pub fn password(
        &self,
        station_call: &str,
        my_call: &str,
        kind: PasswordKind,
        method: PasswordMethod,
    ) -> &str {
        self.lookup(station_call, true)
            .map_or("", |e| e.password(strip_ssid(&normalize_call(my_call)), kind, method))
    }

    /// Text of a kind for a connection: the entry of the exact call, else of the call without
    /// SSID; `None` without entry.
    pub fn text(&self, call: &str, kind: TextKind) -> Option<TextSetting> {
        self.get(call).or_else(|| self.get(strip_ssid(call))).map(|e| e.text(kind))
    }

    /// Sound of an event for a connection, looked up as [`text`](Self::text); undefined values
    /// if the entry has none.
    pub fn sound(&self, call: &str, event: SoundEvent) -> Option<SoundSetting> {
        self.get(call)
            .or_else(|| self.get(strip_ssid(call)))
            .map(|e| e.sound(event).cloned().unwrap_or_default())
    }

    /// Permission of a remote command for `call`. Permissions apply to
    /// the exact call; for SSID 0 `CALL-0` and `CALL` both stand for it, `CALL-0` first. The
    /// grants of an entry without SSID apply only to SSID 0, its denials to all SSIDs without an
    /// entry of their own. Otherwise `global` applies.
    pub fn remote_command_allowed(&self, call: &str, command: &str, global: bool) -> bool {
        let call = normalize_call(call);
        let base = strip_ssid(&call).to_string();
        let get = |c: &str| self.get(c).and_then(|e| e.remote_command(command));
        let state = if call == base || call == format!("{base}-0") {
            get(&format!("{base}-0")).or_else(|| get(&base))
        } else {
            get(&call).or_else(|| get(&base).filter(|allowed| !allowed))
        };
        state.unwrap_or(global)
    }

    /// Remote command `//name` from `station_call` with parameter `params`: without a name the
    /// known name, else the name is stored. Only the station's own entry is changed; an SSID
    /// other than 0 never gets an entry of its own and may only fill in a missing name of the
    /// entry without SSID.
    pub fn remote_name(&mut self, station_call: &str, params: &str) -> NameReply {
        let name = sanitize_remote_name(params);
        let call = normalize_call(station_call);
        let base = strip_ssid(&call).to_string();
        let is_base = call == base || call == format!("{base}-0");
        if name.is_empty() {
            return match self.lookup(&call, true) {
                Some(e) if !e.name.is_empty() => NameReply::Hello(e.name.clone()),
                _ => NameReply::Unknown,
            };
        }
        let target = match self.resolve(&call, is_base) {
            Some(c) => Some(c),
            None => match self.stations.get(&base) {
                Some(e) if !is_base && !e.name.is_empty() && e.name != name => None,
                Some(_) => Some(base),
                None => self.add(&base).ok().map(|e| e.call.clone()),
            },
        };
        match target.and_then(|c| self.update(&c, |e| e.name.clone_from(&name))) {
            Some(()) => NameReply::Hello(name),
            None => NameReply::Error,
        }
    }
}

/// The name from a `//name` parameter: no control characters, no `^` (the name goes into
/// texts whose `^` sequences are interpreted), trimmed, at most [`MAX_REMOTE_NAME`] characters.
pub fn sanitize_remote_name(params: &str) -> String {
    let kept: String = params.chars().filter(|&c| c >= ' ' && c != '^').collect();
    kept.trim().chars().take(MAX_REMOTE_NAME).collect::<String>().trim().to_string()
}

/// Order of the station list: callsign without SSID, then no SSID, then SSIDs by number, then
/// other suffixes; `-2` comes before `-10`.
pub fn compare_calls(a: &str, b: &str) -> Ordering {
    sort_key(a).cmp(&sort_key(b)).then_with(|| a.cmp(b))
}

/// What [`compare_calls`] compares before the callsigns themselves.
fn sort_key(call: &str) -> (String, u8, u32, String) {
    match call.split_once('-') {
        None => (call.to_uppercase(), 0, 0, String::new()),
        Some((base, ssid)) => match ssid.parse::<u32>() {
            Ok(n) => (base.to_uppercase(), 1, n, String::new()),
            Err(_) => (base.to_uppercase(), 2, 0, ssid.to_uppercase()),
        },
    }
}

/// Index of the first callsign from `start` that begins with `prefix` (case-insensitive),
/// wrapping around if `wrap` (type-ahead search of the list).
pub fn find_prefix<S: AsRef<str>>(
    calls: &[S],
    prefix: &str,
    start: usize,
    wrap: bool,
) -> Option<usize> {
    let n = calls.len();
    if n == 0 {
        return None;
    }
    let prefix = prefix.to_uppercase();
    let matches = |i: usize| calls[i].as_ref().to_uppercase().starts_with(&prefix);
    if wrap {
        (0..n).map(|k| (start + k) % n).find(|&i| matches(i))
    } else {
        (start..n).find(|&i| matches(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_revision_counts_changes_only() {
        let mut r = Repository::from_entries([Entry::new("db0abc")]);
        assert_eq!(r.revision(), 0);
        // reading and an update that changes nothing
        assert!(r.get("DB0ABC").is_some());
        assert_eq!(r.name("db0abc"), "");
        assert_eq!(r.update("DB0ABC", |e| e.name.clear()), Some(()));
        assert_eq!(r.update("DL1NONE", |e| e.name.clear()), None);
        assert!(!r.delete("DL1NONE") && !r.rename("DL1NONE", "DL2NONE"));
        assert_eq!(r.add("DB0ABC").err(), Some(AddError::Exists));
        assert_eq!(r.remote_name("DB0ABC", ""), NameReply::Unknown);
        assert_eq!(r.revision(), 0);
        // every change
        r.update("DB0ABC", |e| e.name = "Box".into());
        assert_eq!(r.revision(), 1);
        r.add("DL1XYZ").unwrap();
        assert!(r.rename("DL1XYZ", "DL2XYZ"));
        assert!(r.delete("DL2XYZ"));
        assert_eq!(r.revision(), 4);
        // a station handed out for changes counts as changed
        assert!(r.get_mut("DB0ABC").is_some());
        assert!(r.get_mut("DL1NONE").is_none());
        assert_eq!(r.revision(), 5);
    }

    /// The changed stations are told once each, as they are now; a deleted one as None.
    #[test]
    fn changes_are_taken_by_station() {
        let mut r = Repository::from_entries([Entry::new("DB0ABC"), Entry::new("DB0OLD")]);
        assert!(r.take_changes().is_empty(), "the stations it starts with are no change");
        r.update("DB0ABC", |e| e.name = "Box".into());
        r.update("DB0ABC", |e| e.name = "Digi".into());
        r.update("DB0OLD", |e| e.name.clear());
        r.add("dl1xyz").unwrap();
        assert!(r.rename("DL1XYZ", "DL2XYZ"));
        assert!(r.delete("DB0OLD"));
        let changes: Vec<(String, Option<String>)> =
            r.take_changes().into_iter().map(|(c, e)| (c, e.map(|e| e.name))).collect();
        assert_eq!(
            changes,
            [
                ("DB0ABC".into(), Some("Digi".into())),
                ("DB0OLD".into(), None),
                ("DL1XYZ".into(), None),
                ("DL2XYZ".into(), Some(String::new())),
            ]
        );
        assert!(r.take_changes().is_empty());
        // put: a new station, the same again (no change), a changed one, no callsign
        let mut e = Entry::new("db0new");
        assert!(r.put(e.clone()));
        let revision = r.revision();
        assert!(r.put(e.clone()));
        assert_eq!(r.revision(), revision);
        e.name = "Neu".into();
        assert!(r.put(e));
        assert!(!r.put(Entry::new(" ")));
        let changes = r.take_changes();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].1.as_ref().map(|e| e.name.as_str()), Some("Neu"));
        assert_eq!(r.get("DB0NEW").unwrap().call, "DB0NEW");
    }

    /// Entries that are one station once normalized are merged: the one written as Paxon NT
    /// writes it is kept, the other fills in what it lacks; nothing else is lost.
    #[test]
    fn entries_that_become_one_station_are_merged() {
        use crate::model::{PasswordKey, PasswordKind, PasswordMethod};
        let raw = |call: &str| Entry { call: call.into(), ..Entry::default() };
        let key = |my: &str| PasswordKey::new(my, PasswordKind::User, PasswordMethod::Baycom);
        // from the old program first, then the one of Paxon NT
        let mut old = raw("DB0ABC-$F");
        old.name = "Old box".into();
        old.notes = "only here".into();
        old.station_type = StationType::Box;
        old.set_password(key("DL1ABC"), "old");
        old.set_password(key("DL2ABC"), "second");
        old.remote_commands = vec![("dir".into(), true), ("sys".into(), false)];
        let mut new = raw("DB0ABC-15");
        new.name = "New box".into();
        new.set_password(key("DL1ABC"), "new");
        new.remote_commands = vec![("dir".into(), false)];
        for entries in [vec![old.clone(), new.clone()], vec![new.clone(), old.clone()]] {
            let (r, merged, _) = Repository::from_entries_merged(entries);
            assert_eq!(r.len(), 1);
            let e = r.get("DB0ABC-15").unwrap();
            assert_eq!(e.call, "DB0ABC-15");
            assert_eq!(e.name, "New box", "the value of the canonical entry");
            assert_eq!(e.notes, "only here", "what it lacks from the other");
            assert_eq!(e.station_type, StationType::Box);
            assert_eq!(e.password("DL1ABC", PasswordKind::User, PasswordMethod::Baycom), "new");
            assert_eq!(e.password("DL2ABC", PasswordKind::User, PasswordMethod::Baycom), "second");
            assert_eq!(e.remote_commands, [("dir".into(), false), ("sys".into(), false)]);
            let m = MergedStation { kept: "DB0ABC-15".into(), merged: "DB0ABC-$F".into() };
            assert_eq!(merged, [m]);
        }
        // two forms of the old program: the later one is kept
        let mut a = raw("DB0Q-03");
        a.name = "A".into();
        let mut b = raw("DB0Q--0");
        b.name = "B".into();
        let mut c = raw("db0q-0");
        c.notes = "C".into();
        let (r, merged, _) = Repository::from_entries_merged([a, raw("DB0Q-3"), b, c]);
        assert_eq!(r.get("DB0Q-3").unwrap().name, "A");
        assert_eq!(
            (r.get("DB0Q-0").unwrap().name.as_str(), r.get("DB0Q-0").unwrap().notes.as_str()),
            ("B", "C")
        );
        assert_eq!(merged.len(), 2, "{merged:?}");
        assert_eq!(merged[0].to_string(), "DB0Q-03 merged into DB0Q-3");
    }

    #[test]
    fn legacy_ssids_are_normalized() {
        let (r, _, rejected) = Repository::from_entries_merged(
            ["db0abc-$f", "DB0XY-+3", "DB0Z--0", "DB0Q-03", "DB0R-16", "DB0S-7"].map(Entry::new),
        );
        let calls: Vec<&str> = r.stations.keys().map(String::as_str).collect();
        assert_eq!(calls, ["DB0ABC-15", "DB0Q-3", "DB0S-7", "DB0XY-3", "DB0Z-0"]);
        // SSID 16 is none
        assert_eq!(rejected, ["DB0R-16"]);
        assert_eq!(r.get("DB0ABC-15").unwrap().call, "DB0ABC-15");
        assert!(r.get("DB0ABC-$F").is_some(), "found in the old form too");
    }
}
