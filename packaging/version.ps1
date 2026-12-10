# The product version from the root Cargo.toml (`version` of `[workspace.package]`,
# MAJOR.MINOR.BUILD), for the packaging scripts.
function Get-PaxonVersion([string]$Root) {
    $section = ''
    $release = $null
    foreach ($line in Get-Content (Join-Path $Root 'Cargo.toml')) {
        if ($line -match '^\s*\[') { $section = $line -replace '\s', ''; continue }
        if ($section -eq '[workspace.package]' -and $line -match '^\s*version\s*=\s*"([^"]*)"') {
            $release = $Matches[1]
            break
        }
    }
    if ($release -notmatch '^([0-9]+)\.([0-9]+)\.([0-9]+)$') {
        throw "no version MAJOR.MINOR.BUILD in [workspace.package] of Cargo.toml: '$release'"
    }
    $major, $minor, $build = $Matches[1], $Matches[2], $Matches[3]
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
