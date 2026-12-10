//! The copies of the product version outside `crates/paxon/src/version.rs` and the patterns
//! by which the packaging scripts read it: a version bump that misses one of them fails here,
//! with every push, and not only in the release workflow after the tag.

use paxon::version::{BUILD, VERSION, release};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(file: &str) -> String {
    let path = root().join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The numbers in `text` that are made of digits and dots ("4.0.4003", "0.9").
fn numbers(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(|t| t.trim_matches('.'))
        .filter(|t| !t.is_empty())
        .collect()
}

/// Whether `number` names a version down to the build: three or four parts, the last one a
/// build number of four digits.
fn has_build(number: &str) -> bool {
    let parts: Vec<&str> = number.split('.').collect();
    (3..=4).contains(&parts.len()) && parts.last().is_some_and(|p| p.len() == 4)
}

#[test]
fn the_newest_release_of_the_metainfo_is_this_version() {
    let text = read("packaging/linux/app.paxon.Paxon.metainfo.xml");
    // the first <release>, as the release workflow, the Flatpak and the Snap read it
    let first = text.lines().find(|l| l.contains("<release ")).expect("a <release>");
    assert!(
        first.contains(&format!("version=\"{}\"", release())),
        "the newest <release> is not {}: {}",
        release(),
        first.trim()
    );
    // its link names the tag of the same version
    let url = text.lines().skip_while(|l| !l.contains("<release ")).nth(1).unwrap_or_default();
    assert!(url.contains(&format!("/v{}<", release())), "{}", url.trim());
}

#[test]
fn the_readmes_name_this_version() {
    // README.de.md is the German translation of README.md and is bumped with it
    for file in ["README.md", "README.de.md"] {
        let text = read(file);
        let full = format!("{VERSION}.0.{BUILD}");
        let found: Vec<&str> = numbers(&text).into_iter().filter(|n| has_build(n)).collect();
        assert!(found.contains(&release().as_str()), "{file} does not name {}", release());
        for n in found {
            assert!(n == release() || n == full, "{file} names the version {n}, not {}", release());
        }
    }
}

#[test]
fn the_helpers_tell_versions_from_other_numbers() {
    assert_eq!(
        numbers("now `v4.0.4003`) and (4.0.0.4003). 0.9"),
        ["4.0.4003", "4.0.0.4003", "0.9"]
    );
    assert!(has_build("4.0.4003") && has_build("4.0.0.4003"));
    assert!(!has_build("4.0.0") && !has_build("0.9") && !has_build("127.0.0.1"));
}

/// The line `pub const <name>: <type> = <value>;` of version.rs, which must be there exactly
/// once and with nothing behind it: `sed -n 's/^…;/\1/p'` prints every line that matches,
/// with what follows the match.
fn constant<'a>(source: &'a str, prefix: &str) -> &'a str {
    let lines: Vec<&str> = source.lines().filter(|l| l.starts_with(prefix)).collect();
    assert_eq!(lines.len(), 1, "`{prefix}` must begin exactly one line of version.rs");
    // version.ps1 searches the whole text and takes the first match
    assert_eq!(source.matches(prefix).count(), 1, "`{prefix}` is in version.rs more than once");
    lines[0][prefix.len()..].strip_suffix(';').unwrap_or_else(|| {
        panic!("the line of `{prefix}` must end with the `;` of the constant: {}", lines[0])
    })
}

#[test]
fn the_packaging_scripts_find_the_version() {
    // the patterns as the scripts have them; a script that changes them changes this test
    let sh = read("packaging/version.sh");
    assert!(sh.contains(r#"sed -n 's/^pub const VERSION: &str = "\([0-9.]*\)";/\1/p'"#));
    assert!(sh.contains(r"sed -n 's/^pub const BUILD: u32 = \([0-9]*\);/\1/p'"));
    let ps = read("packaging/version.ps1");
    assert!(ps.contains(r#"'pub const VERSION: &str = "([0-9]+)\.([0-9]+)";'"#));
    assert!(ps.contains("'pub const BUILD: u32 = ([0-9]+);'"));

    let source = read("crates/paxon/src/version.rs");
    // VERSION: "major.minor" in quotes, digits only (version.ps1 wants exactly two parts)
    let value = constant(&source, "pub const VERSION: &str = ");
    let inner = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).expect("a string");
    let parts: Vec<&str> = inner.split('.').collect();
    assert_eq!(parts.len(), 2, "VERSION is major.minor: {inner}");
    assert!(parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())));
    assert_eq!(inner, VERSION);
    // BUILD: digits only
    let value = constant(&source, "pub const BUILD: u32 = ");
    assert!(!value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()), "BUILD: {value}");
    assert_eq!(value, BUILD.to_string());
}
