# The product version from the root Cargo.toml (`version` of `[workspace.package]`,
# MAJOR.MINOR.BUILD), for the packaging scripts (sourced).
# Sets PAXON_MAJOR_MINOR (4.0), PAXON_BUILD (4000), PAXON_PRODUCT (4.0.0),
# PAXON_RELEASE (4.0.4000: release tag, file and package names, package versions, AppStream
# release), PAXON_FULL (4.0.0.4000: file version of the Windows programs),
# PAXON_DISPLAY ("4.0 (Build 4000)").
_cargo_toml="$(dirname "${BASH_SOURCE[0]}")/../Cargo.toml"
# the first `version = "…"` of the section [workspace.package]; a CR (a checkout with CR LF)
# and a comment behind the value are passed over
PAXON_RELEASE=$(tr -d '\r' < "$_cargo_toml" | awk '
    /^[[:space:]]*\[/ { section = $0; gsub(/[[:space:]]/, "", section); next }
    section == "[workspace.package]" && /^[[:space:]]*version[[:space:]]*=/ {
        if (match($0, /"[^"]*"/)) { print substr($0, RSTART + 1, RLENGTH - 2); exit }
    }')
if ! [[ "$PAXON_RELEASE" =~ ^([0-9]+\.[0-9]+)\.([0-9]+)$ ]]; then
    echo "no version MAJOR.MINOR.BUILD in [workspace.package] of $_cargo_toml: '$PAXON_RELEASE'" >&2
    exit 1
fi
PAXON_MAJOR_MINOR=${BASH_REMATCH[1]}
PAXON_BUILD=${BASH_REMATCH[2]}
PAXON_PRODUCT="$PAXON_MAJOR_MINOR.0"
PAXON_FULL="$PAXON_PRODUCT.$PAXON_BUILD"
PAXON_DISPLAY="$PAXON_MAJOR_MINOR (Build $PAXON_BUILD)"
