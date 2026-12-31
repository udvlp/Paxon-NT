//! Which program a core or client is, by what it says of itself: a build of a Paxon release (its
//! name is sealed with a key of `[builds]`), a Paxon without the seal (built by somebody else, a
//! fork), another program by its name, or none named (Paxon before 4.0.4070, the app). It is
//! logged and counted, nothing depends on it: whoever wants to can say anything.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;

use crate::protocol::{Bound, BuildKey, Program};

/// `[builds]` of the settings file.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BuildSettings {
    /// The file with the keys of the release builds, 64 hexadecimal digits a line; empty: the
    /// relay does not tell release builds from others.
    pub key_file: String,
}

/// The names of Paxon's own programs.
const OWN: [&str; 2] = ["Paxon NT", "Paxon Remote"];

/// How much of a name or a version is logged.
const SHOWN: usize = 32;

/// Whose a program is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A build of a release.
    Release,
    /// Named as Paxon, not sealed.
    Unsealed,
    /// It has another name.
    Other,
    /// It does not say.
    Silent,
}

/// The keys of the release builds, those of earlier ones too.
pub struct Builds(Vec<BuildKey>);

impl Builds {
    pub fn new(settings: &BuildSettings) -> Result<Builds, String> {
        let path = &settings.key_file;
        if path.is_empty() {
            return Ok(Builds(Vec::new()));
        }
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        // (never the line itself: it may be a key with a slip)
        let key = |(n, line): (usize, &str)| {
            BuildKey::parse(line).ok_or_else(|| format!("{path}, line {}: not a key", n + 1))
        };
        let lines = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
        let keys = lines.map(key).collect::<Result<Vec<_>, _>>()?;
        if keys.is_empty() {
            return Err(format!("{path}: no key"));
        }
        Ok(Builds(keys))
    }

    /// Whether release builds can be told.
    pub fn known(&self) -> bool {
        !self.0.is_empty()
    }

    /// Whose `program` is, and how the log names it.
    pub fn of(&self, program: Option<&Program>, bound: Bound<'_>) -> (Origin, String) {
        let Some(p) = program else { return (Origin::Silent, "program not named".into()) };
        let named = format!("{} {}", shown(&p.name), shown(&p.version));
        if self.0.iter().any(|k| p.sealed(k, bound)) {
            (Origin::Release, format!("{named} (release build)"))
        } else if !OWN.contains(&p.name.as_str()) {
            (Origin::Other, format!("{named} (not Paxon)"))
        } else if self.known() {
            (Origin::Unsealed, format!("{named} (not a release build)"))
        } else {
            (Origin::Unsealed, named)
        }
    }
}

/// What a peer sent, as it may stand in the log: a short piece of printable ASCII.
fn shown(text: &str) -> String {
    let printable = |c: char| if c.is_ascii_graphic() || c == ' ' { c } else { '?' };
    text.chars().take(SHOWN).map(printable).collect()
}

/// How many of each [`Origin`] there were.
#[derive(Default)]
pub struct Counts([AtomicU64; 4]);

impl Counts {
    pub fn count(&self, origin: Origin) {
        self.0[origin as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// "5 release, 1 unsealed, 0 other, 3 not named"
    pub fn text(&self) -> String {
        let n = |o: Origin| self.0[o as usize].load(Ordering::Relaxed);
        format!(
            "{} release, {} unsealed, {} other, {} not named",
            n(Origin::Release),
            n(Origin::Unsealed),
            n(Origin::Other),
            n(Origin::Silent)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builds(text: &str) -> Result<Builds, String> {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("keys");
        std::fs::write(&file, text).unwrap();
        Builds::new(&BuildSettings { key_file: file.to_str().unwrap().into() })
    }

    #[test]
    fn programs_are_told_by_seal_and_name() {
        let (old, new) = ("11".repeat(32), "22".repeat(32));
        let keys = builds(&format!("{old}\r\n\n{new}\n")).unwrap();
        let none = Builds::new(&BuildSettings::default()).unwrap();
        let bound = Bound::Login { key: &[1; 32], nonce: &[2; 32] };
        let program = |name: &str, key: Option<&str>| {
            let key = key.map(|k| BuildKey::parse(k).unwrap());
            Program::new(name, "4.0.4070", key.as_ref(), bound)
        };
        let of = |b: &Builds, p: &Program| {
            let (origin, text) = b.of(Some(p), bound);
            (origin, text)
        };
        for key in [&old, &new] {
            let p = program("Paxon NT", Some(key));
            assert_eq!(
                of(&keys, &p),
                (Origin::Release, "Paxon NT 4.0.4070 (release build)".into())
            );
            assert_eq!(of(&none, &p), (Origin::Unsealed, "Paxon NT 4.0.4070".into()));
        }
        let own_key = "33".repeat(32);
        for key in [None, Some(own_key.as_str())] {
            let unsealed = "Paxon NT 4.0.4070 (not a release build)".to_string();
            assert_eq!(of(&keys, &program("Paxon NT", key)), (Origin::Unsealed, unsealed));
            let other = "Fork 4.0.4070 (not Paxon)".to_string();
            assert_eq!(of(&keys, &program("Fork", key)), (Origin::Other, other.clone()));
            assert_eq!(of(&none, &program("Fork", key)), (Origin::Other, other));
        }
        assert_eq!(keys.of(None, bound), (Origin::Silent, "program not named".into()));
    }

    #[test]
    fn a_name_writes_no_lines_of_its_own_into_the_log() {
        let bound = Bound::Login { key: &[1; 32], nonce: &[2; 32] };
        let p = Program::new(&"x\n\u{1b}ü".repeat(100), "1\r", None, bound);
        let text = Builds(Vec::new()).of(Some(&p), bound).1;
        assert_eq!(text, format!("{} 1? (not Paxon)", "x???".repeat(8)));
    }

    #[test]
    fn a_file_without_keys_is_an_error_that_shows_none() {
        assert!(builds("\n").is_err());
        let slip = format!("{}\n{}x", "11".repeat(32), "22".repeat(32));
        let e = builds(&slip).err().unwrap();
        assert!(e.ends_with("line 2: not a key"), "{e}");
        assert!(Builds::new(&BuildSettings { key_file: "none/there".into() }).is_err());
    }

    #[test]
    fn origins_are_counted() {
        let c = Counts::default();
        for o in [Origin::Release, Origin::Release, Origin::Unsealed, Origin::Silent] {
            c.count(o);
        }
        assert_eq!(c.text(), "2 release, 1 unsealed, 0 other, 1 not named");
    }
}
