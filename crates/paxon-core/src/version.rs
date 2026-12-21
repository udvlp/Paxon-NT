// The product version: 4.0, following Paxon 3.8 (Delphi), which this program continues. It is
// set only as the version of the workspace in the root Cargo.toml (`[workspace.package]`,
// MAJOR.MINOR.BUILD, e.g. 4.0.4005) and taken from there here. Read by build.rs (Windows
// version resource) and by the program; the packaging scripts and the release workflow read
// Cargo.toml themselves (packaging/version.sh, version.ps1; the tag vMAJOR.MINOR.BUILD).

/// Major and minor version, as Paxon shows it ("Paxon 4.0").
pub const VERSION: &str =
    concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"));
/// Build number: the fourth part of the file version and the third of the release version
/// VERSION.BUILD ("4.0.4005"), which the main window's title shows, as Paxon 3.8 did
/// ("Paxon 3.8.3034"). Paxon NT counts from 4000; raised for every release.
pub const BUILD: u32 = parse_build(env!("CARGO_PKG_VERSION_PATCH"));
/// The release version VERSION.BUILD ("4.0.4005"), as the title of the main window, the about
/// dialog, the splash screen and the release files show it, and other stations see it: in the
/// SID ("{Paxon-4.0.4005-D}") and the answer to `//version`.
pub const RELEASE: &str = env!("CARGO_PKG_VERSION");
/// The release version as a `String`.
pub fn release() -> String {
    RELEASE.to_string()
}
/// Major, minor and release ("4.0.0"): in the settings (the version that last ran).
pub const PRODUCT: &str =
    concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"), ".0");
/// The processor architecture the program was built for, as the packages name it ("x64",
/// "x86", "arm64", "armhf"); the about dialog shows it after the version. The macOS universal app
/// holds both of its builds, each naming its own.
pub const ARCH: &str = match std::env::consts::ARCH.as_bytes() {
    b"x86_64" => "x64",
    b"x86" => "x86",
    b"aarch64" => "arm64",
    b"arm" => "armhf",
    _ => std::env::consts::ARCH,
};
/// The last year of the copyright: the year of the newest release. Set only here; the test
/// `crates/paxon/tests/version.rs` checks it against the newest release of the metainfo and
/// the copies in `LICENSE.md`, the READMEs and the packaging, so the first release of a new
/// year fails there until it is raised.
macro_rules! copyright_year {
    () => {
        "2026"
    };
}
/// The last year of the copyright (`copyright_year!`).
pub const COPYRIGHT_YEAR: &str = copyright_year!();
/// Copyright line of the version resource and the bundles.
pub const COPYRIGHT: &str =
    concat!("1996-", copyright_year!(), " Ulf Haueisen, Frankfurt, Germany. MIT License.");

/// What `--version` prints, the same for `paxon` and `paxon-core`: the release version with
/// its build ("Paxon NT 4.0.4037") and the copyright line.
pub fn version_text() -> String {
    format!("Paxon NT {RELEASE}\n{COPYRIGHT}")
}

/// The build number of the version's third part; the build fails for anything but digits
/// (a pre-release or build suffix is no version of Paxon) or a build out of the range of a
/// file version part.
const fn parse_build(text: &str) -> u32 {
    let bytes = text.as_bytes();
    assert!(!bytes.is_empty(), "the version has no build");
    assert!(env!("CARGO_PKG_VERSION_PRE").is_empty(), "the version has a pre-release part");
    let mut n: u32 = 0;
    let mut i = 0;
    while i < bytes.len() {
        let d = bytes[i];
        assert!(d.is_ascii_digit(), "the build is not a number");
        n = n * 10 + (d - b'0') as u32;
        assert!(n <= 0xFFFF, "the build does not fit into a part of the file version");
        i += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_the_version() {
        assert_eq!(PRODUCT, format!("{VERSION}.0"));
        assert_eq!(RELEASE, format!("{VERSION}.{BUILD}"));
        assert_eq!(parse_build("4005"), 4005);
        assert_eq!(parse_build("0"), 0);
    }

    #[test]
    fn the_architecture() {
        #[cfg(target_arch = "x86_64")]
        assert_eq!(ARCH, "x64");
        #[cfg(target_arch = "x86")]
        assert_eq!(ARCH, "x86");
        #[cfg(target_arch = "aarch64")]
        assert_eq!(ARCH, "arm64");
        #[cfg(target_arch = "arm")]
        assert_eq!(ARCH, "armhf");
    }
}
