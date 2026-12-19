# The relay's own version from crates/paxon-relay/Cargo.toml (`version` of `[package]`,
# MAJOR.MINOR.PATCH), for build.sh and relay.yml (sourced). Sets RELAY_VERSION; the release tag
# is relay-v$RELAY_VERSION.
_relay_toml="$(dirname "${BASH_SOURCE[0]}")/../../crates/paxon-relay/Cargo.toml"
# the first `version = "…"` of the section [package]; a CR (a checkout with CR LF) and a comment
# behind the value are passed over
RELAY_VERSION=$(tr -d '\r' < "$_relay_toml" | awk '
    /^[[:space:]]*\[/ { section = $0; gsub(/[[:space:]]/, "", section); next }
    section == "[package]" && /^[[:space:]]*version[[:space:]]*=/ {
        if (match($0, /"[^"]*"/)) { print substr($0, RSTART + 1, RLENGTH - 2); exit }
    }')
if ! [[ "$RELAY_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "no version MAJOR.MINOR.PATCH in [package] of $_relay_toml: '$RELAY_VERSION'" >&2
    exit 1
fi
