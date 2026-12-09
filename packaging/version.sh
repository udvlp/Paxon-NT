# The product version from crates/paxon/src/version.rs, for the packaging scripts (sourced).
# Sets PAXON_MAJOR_MINOR (4.0), PAXON_BUILD (4000), PAXON_PRODUCT (4.0.0),
# PAXON_RELEASE (4.0.4000: release tag, file and package names, package versions, AppStream
# release), PAXON_FULL (4.0.0.4000: file version of the Windows programs),
# PAXON_DISPLAY ("4.0 (Build 4000)").
_version_rs="$(dirname "${BASH_SOURCE[0]}")/../crates/paxon/src/version.rs"
PAXON_MAJOR_MINOR=$(sed -n 's/^pub const VERSION: &str = "\([0-9.]*\)";/\1/p' "$_version_rs")
PAXON_BUILD=$(sed -n 's/^pub const BUILD: u32 = \([0-9]*\);/\1/p' "$_version_rs")
if [ -z "$PAXON_MAJOR_MINOR" ] || [ -z "$PAXON_BUILD" ]; then
    echo "version not found in $_version_rs" >&2
    exit 1
fi
PAXON_PRODUCT="$PAXON_MAJOR_MINOR.0"
PAXON_RELEASE="$PAXON_MAJOR_MINOR.$PAXON_BUILD"
PAXON_FULL="$PAXON_PRODUCT.$PAXON_BUILD"
PAXON_DISPLAY="$PAXON_MAJOR_MINOR (Build $PAXON_BUILD)"
