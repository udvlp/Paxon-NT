//! `--edit`: the settings in an editor, as `visudo` does it: a copy is changed, looked over as
//! `--check` does, and only then taken, with the service stopped meanwhile.

use std::io::Write;
use std::path::{Path, PathBuf};

use config::Config;
use paxon_base::private::open_private;
use paxon_engine::check;
use paxon_system::service::Scope;

use super::ask::Ask;
use super::{apply, check as cli_check};

const EDITORS: &[&str] = if cfg!(windows) { &["notepad.exe"] } else { &["editor", "nano", "vi"] };

/// What came of the copy.
#[derive(Debug, PartialEq, Eq)]
enum Edited {
    /// To be taken.
    Text(String),
    Unchanged,
    /// The user does not want it.
    Given,
}

/// Has the user edit `settings`.
pub(super) fn run(settings: &Path) -> Result<(), String> {
    apply::possible(settings, "--edit")?;
    let fail = |e: std::io::Error| format!("{}: {e}", settings.display());
    let before = match std::fs::read_to_string(settings) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!(
                "{}\npaxon-core --setup-core or --setup-paxnet writes a first one",
                fail(e)
            ));
        }
        read => read.map_err(fail)?,
    };
    let system = apply::scope_of(settings) == Some(Scope::System);
    // (passwords are in it: for this user only, and gone at the end)
    let dir = PrivateFolder::new().map_err(|e| format!("a folder for the copy: {e}"))?;
    let copy = dir.0.join("paxon.toml");
    open_private(&copy, true)
        .and_then(|mut f| f.write_all(before.as_bytes()))
        .map_err(|e| format!("{}: {e}", copy.display()))?;

    let (mut input, mut out) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut ask = Ask::new(&mut input, &mut out, false);
    let now = || std::fs::read_to_string(settings).unwrap_or_default();
    let text = match edited(&before, &copy, system, &mut ask, open_editor, now)? {
        Edited::Text(t) => t,
        Edited::Unchanged => {
            println!("nothing changed");
            return Ok(());
        }
        Edited::Given => {
            println!("the settings stay as they were");
            return Ok(());
        }
    };
    let write = || Config::write_text(settings, &text).map_err(|e| e.to_string());
    let restarted = match apply::apply(settings, write) {
        Ok(r) => r,
        Err(e) => {
            // (not the work of the user, too)
            std::mem::forget(dir);
            return Err(format!("{e}\nwhat you have edited is in {}", copy.display()));
        }
    };
    let then = if restarted { "; the service runs with them" } else { "" };
    println!("{} written{then}", settings.display());
    Ok(())
}

/// A folder of this program's only its user can look into, removed when dropped (with what the
/// editor left there).
struct PrivateFolder(PathBuf);

impl PrivateFolder {
    fn new() -> std::io::Result<PrivateFolder> {
        let path = std::env::temp_dir().join(format!("paxon-{:032x}", tempname::random()));
        #[allow(unused_mut, reason = "for the rights on Unix")]
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        // (fails for one that is there already)
        b.create(&path)?;
        Ok(PrivateFolder(path))
    }
}

impl Drop for PrivateFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The editor of the user, else the first one there is, on `file`.
fn open_editor(file: &Path) -> Result<(), String> {
    let named = ["SUDO_EDITOR", "VISUAL", "EDITOR"].iter().filter_map(|v| std::env::var(v).ok());
    let named = named.map(|e| e.trim().to_string()).find(|e| !e.is_empty());
    let all = match &named {
        Some(e) => vec![e.as_str()],
        None => EDITORS.to_vec(),
    };
    for editor in all {
        // (a path with spaces, or a name with options)
        let mut words = editor.split_whitespace();
        let (program, options) = match Path::new(editor).exists() {
            true => (editor, Vec::new()),
            false => (words.next().unwrap_or(editor), words.collect()),
        };
        match std::process::Command::new(program).args(options).arg(file).status() {
            Ok(s) if s.success() => return Ok(()),
            Ok(s) => return Err(format!("{editor}: {s}; nothing changed")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && named.is_none() => {}
            Err(e) => return Err(format!("{editor}: {e}")),
        }
    }
    Err(format!("no editor ({}); name one with EDITOR", EDITORS.join(", ")))
}

/// Lets `editor` change the file `copy`, which has the text `before`, until it is right or the
/// user has had enough of it; `now` is what the settings are at the end.
fn edited(
    before: &str,
    copy: &Path,
    system: bool,
    ask: &mut Ask<'_>,
    editor: impl Fn(&Path) -> Result<(), String>,
    now: impl Fn() -> String,
) -> Result<Edited, String> {
    loop {
        editor(copy)?;
        let text = std::fs::read_to_string(copy);
        if text.as_ref().is_ok_and(|t| t == before) {
            return Ok(Edited::Unchanged);
        }
        let (mut found, usable) = match check::check_file(copy) {
            Ok((config, mut found)) => {
                found.extend(cli_check::serial_ports(&config, system));
                (found, true)
            }
            // (named by the settings, not by the copy)
            Err(e) => (vec![e.replace(&format!("{}: ", copy.display()), "")], false),
        };
        if now() != before {
            found.push(
                "the settings have been changed meanwhile, by a window or a sysop: \
                 to save takes that back"
                    .into(),
            );
        }
        match text {
            Ok(t) if found.is_empty() => return Ok(Edited::Text(t)),
            text => {
                for f in &found {
                    ask.say(&format!("- {f}"));
                }
                let (question, of) = if usable {
                    ("e = edit again, s = save all the same, q = quit without saving", "esq")
                } else {
                    ("the core cannot read this: e = edit again, q = quit without saving", "eq")
                };
                match (ask.letter(question, of, 'e')?, text) {
                    ('s', Ok(t)) => return Ok(Edited::Text(t)),
                    ('q', _) => return Ok(Edited::Given),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const BEFORE: &str = "version = 1\n";

    /// What comes of the editions `texts`, one after the other, with the answers `input`; and
    /// what was said.
    fn editing(texts: &[&str], input: &str, now: &str) -> (Result<Edited, String>, String) {
        let dir = PrivateFolder::new().unwrap();
        let copy = dir.0.join("paxon.toml");
        std::fs::write(&copy, BEFORE).unwrap();
        let left = RefCell::new(texts.iter());
        let editor = |f: &Path| {
            let text = left.borrow_mut().next().expect("edited once more");
            std::fs::write(f, text).map_err(|e| e.to_string())
        };
        let (mut input, mut out) = (input.as_bytes(), Vec::new());
        let mut ask = Ask::new(&mut input, &mut out, false);
        let done = edited(BEFORE, &copy, false, &mut ask, editor, || now.to_string());
        assert!(left.borrow_mut().next().is_none());
        (done, String::from_utf8(out).unwrap())
    }

    #[test]
    fn only_what_is_right_is_taken() {
        let good = "version = 1\n# mine\n[general]\nlanguage = \"en\"\n";
        let typo = "version = 1\n[general]\nlanguge = \"en\"\n";
        let broken = "version = 1\n[general\n";
        let text = |t: &str| Ok(Edited::Text(t.to_string()));
        assert_eq!(editing(&[good], "", BEFORE), (text(good), String::new()));
        assert_eq!(editing(&[BEFORE], "", BEFORE).0, Ok(Edited::Unchanged));
        // a mistake is shown, and may be saved when the core can read the rest
        let (done, said) = editing(&[typo, good], "e\n", BEFORE);
        assert!(done == text(good) && said.contains("general.languge: no setting"), "{said}");
        assert_eq!(editing(&[typo], "s\n", BEFORE).0, text(typo));
        let (done, said) = editing(&[broken, broken], "s\ne\nq\n", BEFORE);
        assert!(
            done == Ok(Edited::Given) && said.contains("- TOML") || said.contains("line 2"),
            "{said}"
        );
        // the end of the input saves nothing
        assert!(editing(&[typo], "", BEFORE).0.is_err());
        // somebody else has changed them
        let (done, said) = editing(&[good], "q\n", typo);
        assert!(done == Ok(Edited::Given) && said.contains("changed meanwhile"), "{said}");
    }
}
