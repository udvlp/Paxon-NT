# The product version from crates/paxon/src/version.rs, for the packaging scripts.
function Get-PaxonVersion([string]$Root) {
    $text = Get-Content -Raw (Join-Path $Root 'crates\paxon\src\version.rs')
    if ($text -notmatch 'pub const VERSION: &str = "([0-9]+)\.([0-9]+)";') { throw 'VERSION not found in version.rs' }
    $major, $minor = $Matches[1], $Matches[2]
    if ($text -notmatch 'pub const BUILD: u32 = ([0-9]+);') { throw 'BUILD not found in version.rs' }
    $build = $Matches[1]
    [pscustomobject]@{
        Major   = $major
        Minor   = $minor
        Build   = $build
        # 4.0.0.4000: file versions of the programs and the installer
        Full    = "$major.$minor.0.$build"
        # 4.0.4000: release tag, file names, version in the uninstall entry
        Release = "$major.$minor.$build"
        # Paxon 4.0 (Build 4000)
        Display = "$major.$minor (Build $build)"
    }
}
