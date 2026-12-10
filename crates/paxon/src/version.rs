// The product version, the single place it is set: 4.0, following Paxon 3.8 (Delphi), which
// this program continues; not the version of the Rust crates. Read by build.rs (Windows version
// resource), by the program, by the packaging scripts in packaging/ (they parse the constants
// below, so keep the form `pub const NAME: type = value;`) and by the release workflow (the tag
// vVERSION.BUILD, e.g. v4.0.4000).

/// Major and minor version, as Paxon shows it ("Paxon 4.0").
pub const VERSION: &str = "4.0";
/// Build number: the fourth part of the file version and the third of the release version
/// VERSION.BUILD ("4.0.4000"), which the main window's title shows, as Paxon 3.8 did
/// ("Paxon 3.8.3034"). Paxon NT counts from 4000; raise it for every release.
pub const BUILD: u32 = 4005;
/// The release version VERSION.BUILD ("4.0.4002"), as the title of the main window, the about
/// dialog, the splash screen and the release files show it.
pub fn release() -> String {
    format!("{VERSION}.{BUILD}")
}
/// Major, minor and release. In the SID ("{Paxon-4.0.0-D}"), `//version` and the settings.
pub const PRODUCT: &str = "4.0.0";
/// Copyright line of the version resource and the bundles.
pub const COPYRIGHT: &str = "1996-2026 Ulf Haueisen, Frankfurt, Germany. MIT License.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_version_matches() {
        assert_eq!(PRODUCT, format!("{VERSION}.0"));
    }
}
