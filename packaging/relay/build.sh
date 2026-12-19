#!/usr/bin/env bash
# Builds the relay's archive for self-hosting in out/ (one per relay release and architecture,
# relay.yml; not part of the program's packages):
#   paxon-relay-<version>-linux-<arch>.tar.gz
#       paxon-relay           the relay server (crates/paxon-relay)
#       paxon-relay.service   the systemd unit, relay.toml the settings with their defaults
#       README.md             how to install and run it, LICENSE.md
# <version> is the relay's own (crates/paxon-relay/Cargo.toml, not the program's), <arch> that of
# the machine (uname -m): x86_64 or aarch64.
#
#   packaging/relay/build.sh [--no-build]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
. "$here/version.sh"

build=1
for a in "$@"; do
    case $a in
        --no-build) build=0 ;;
        *) echo "unknown option $a" >&2; exit 2 ;;
    esac
done
case $(uname -m) in
    x86_64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;;
esac

if [ $build = 1 ]; then
    cargo build --profile dist --locked -p paxon-relay --manifest-path "$root/Cargo.toml"
fi
exe="${CARGO_TARGET_DIR:-$root/target}/dist/paxon-relay"
[ -x "$exe" ] || { echo "missing $exe" >&2; exit 1; }

out="$root/out"
name="paxon-relay-$RELAY_VERSION-linux-$arch"
stages="$out/stage/relay"
stage="$stages/$name"
rm -rf "$stages"
mkdir -p "$stage"
install -m 755 "$exe" "$stage/paxon-relay"
strip "$stage/paxon-relay" 2>/dev/null || true
install -m 644 "$here/paxon-relay.service" "$here/relay.toml" "$here/README.md" \
    "$root/LICENSE.md" "$stage/"
tar -C "$stages" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"
echo "tar.gz: $out/$name.tar.gz"
