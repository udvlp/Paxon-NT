//! The copies of the product version outside the root `Cargo.toml` (where it is set) and the
//! patterns by which the packaging scripts read it: a version bump that misses one of them
//! fails here, with every push, and not only in the release workflow after the tag.

use paxon::version::{BUILD, COPYRIGHT, COPYRIGHT_YEAR, VERSION, release};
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
    // the first <release>, as the release workflow reads it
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
fn the_picture_of_the_metainfo_is_in_the_repository() {
    // the AppImage catalog loads it from there
    let text = read("packaging/linux/app.paxon.Paxon.metainfo.xml");
    let (_, rest) = text
        .split_once(">https://raw.githubusercontent.com/udvlp/Paxon-NT/main/")
        .expect("an <image> from the repository");
    let (file, _) = rest.split_once("</image>").expect("the end of the <image>");
    assert!(root().join(file).is_file(), "{file}");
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

/// The `version` of `[workspace.package]` in the root Cargo.toml, found the way
/// packaging/version.sh and version.ps1 find it: the first `version = "…"` line of that
/// section.
fn workspace_version(manifest: &str) -> Option<String> {
    let mut section = String::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line.chars().filter(|c| !c.is_whitespace()).collect();
        } else if section == "[workspace.package]"
            && let Some(value) = line.strip_prefix("version")
            && let Some(value) = value.trim_start().strip_prefix('=')
        {
            let value = value.trim_start().strip_prefix('"')?;
            return value.split_once('"').map(|(v, _)| v.to_string());
        }
    }
    None
}

#[test]
fn the_version_is_set_in_cargo_toml() {
    let manifest = read("Cargo.toml");
    let version = workspace_version(&manifest).expect("version in [workspace.package]");
    assert_eq!(version, release());
    // MAJOR.MINOR.BUILD, digits only, as the scripts take it apart
    let parts: Vec<&str> = version.split('.').collect();
    assert_eq!(parts.len(), 3, "MAJOR.MINOR.BUILD: {version}");
    assert!(parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())));
    assert_eq!(format!("{}.{}", parts[0], parts[1]), VERSION);
    assert_eq!(parts[2], BUILD.to_string());
    // the program's package takes it from there
    let package = read("crates/paxon/Cargo.toml");
    assert!(package.lines().any(|l| l.trim() == "version.workspace = true"));
}

#[test]
fn the_helper_finds_the_version_of_the_section() {
    let manifest = "[package]\nversion = \"1.2.3\"\n[workspace.package]\n# x\nversion = \"4.0.4005\" # y\nversion = \"9.9.9\"\n[ workspace.package.x ]\nversion = \"0\"";
    assert_eq!(workspace_version(manifest).as_deref(), Some("4.0.4005"));
    assert_eq!(workspace_version("[workspace]\nversion = \"1.0.0\""), None);
}

#[test]
fn the_packaging_scripts_read_cargo_toml() {
    // the scripts as they are; one that changes its way of reading changes this test
    let sh = read("packaging/version.sh");
    assert!(sh.contains(r#"_cargo_toml="$(dirname "${BASH_SOURCE[0]}")/../Cargo.toml""#));
    assert!(sh.contains(r#"section == "[workspace.package]""#));
    assert!(sh.contains(r"^([0-9]+\.[0-9]+)\.([0-9]+)$"));
    let ps = read("packaging/version.ps1");
    assert!(ps.contains("$section -eq '[workspace.package]'"));
    assert!(ps.contains(r#"'^\s*version\s*=\s*"([^"]*)"'"#));
    // nothing reads version.rs for the version any more
    for file in [
        "packaging/version.sh",
        "packaging/version.ps1",
        ".github/workflows/release.yml",
        "packaging/macos/build.sh",
        "packaging/arch/build.sh",
    ] {
        assert!(!read(file).contains("version.rs"), "{file} still names version.rs");
    }
}

/// packaging/version.sh itself, where there is a bash (CI on Linux and macOS).
#[cfg(unix)]
#[test]
fn version_sh_gives_this_version() {
    let script = root().join("packaging/version.sh");
    let out = std::process::Command::new("bash")
        .arg("-c")
        .arg(r#". "$1" && echo "$PAXON_RELEASE $PAXON_FULL $PAXON_DISPLAY""#)
        .arg("bash")
        .arg(&script)
        .output();
    let Ok(out) = out else { return eprintln!("no bash: skipped") };
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("{} {VERSION}.0.{BUILD} {VERSION} (Build {BUILD})", release())
    );
}

#[test]
fn the_copyright_runs_to_the_year_of_the_newest_release() {
    let text = read("packaging/linux/app.paxon.Paxon.metainfo.xml");
    let first = text.lines().find(|l| l.contains("<release ")).expect("a <release>");
    let year = first.split("date=\"").nth(1).and_then(|d| d.get(..4)).expect("a date");
    assert_eq!(COPYRIGHT_YEAR, year, "copyright_year! in version.rs is not the newest release's");
    assert!(COPYRIGHT.starts_with(&format!("1996-{year} ")), "{COPYRIGHT}");
    // the copies outside the program; each span from 1996 ends in that year
    let installer = ["de", "en", "es", "fr", "it", "nl", "pt"]
        .map(|l| format!("packaging/windows/License-{l}.txt"))
        .into_iter()
        .chain(
            ["dutch", "english", "french", "german", "italian", "portuguese", "spanish"]
                .map(|l| format!("packaging/windows/lang-{l}.nsh")),
        );
    let files = [
        "LICENSE.md",
        "README.md",
        "README.de.md",
        "packaging/README.txt",
        "packaging/linux/build.sh",
        "packaging/macos/Info.plist",
        "packaging/windows/paxon.nsi",
    ];
    for file in files.map(String::from).into_iter().chain(installer) {
        let file = file.as_str();
        let text = read(file);
        let spans: Vec<&str> = ["1996-", "1996–"]
            .iter()
            .flat_map(|from| text.match_indices(from).map(|(i, f)| &text[i + f.len()..]))
            .map(|rest| rest.get(..4).unwrap_or(rest))
            .collect();
        assert!(!spans.is_empty(), "{file} has no copyright 1996-{year}");
        for end in spans {
            assert_eq!(end, year, "{file} names the copyright up to {end}, not {year}");
        }
    }
}
