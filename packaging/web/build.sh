#!/usr/bin/env bash
# Builds the window for the browser into out/web:
#   index.html, newest.js   lead to the newest version of the protocol
#   v<N>/                   the page and the program for cores of protocol version N
#                           (proto::VERSION); earlier ones stay beside it on the server
# and packs that into out/paxon-web-<version>.tar.gz.
#
# Needs the target wasm32-unknown-unknown and wasm-bindgen (wasm-bindgen-cli) in the version of
# wasm-bindgen in Cargo.lock; WASM_BINDGEN names the program. wasm-opt (binaryen) makes the
# program smaller where it is there.
#
#   packaging/web/build.sh [--no-build] [--profile NAME]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
. "$root/packaging/version.sh"

build=1
profile=web
while [ $# -gt 0 ]; do
    case $1 in
        --no-build) build=0 ;;
        --profile) shift; profile=$1 ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
    shift
done
bindgen=${WASM_BINDGEN:-wasm-bindgen}
target=${CARGO_TARGET_DIR:-$root/target}
[ $build = 0 ] || cargo build --profile "$profile" --locked --target wasm32-unknown-unknown \
    -p paxon-web --manifest-path "$root/Cargo.toml"

protocol=$(sed -n 's/^pub const VERSION: u16 = \([0-9]*\);$/\1/p' "$root/crates/proto/src/lib.rs")
[ -n "$protocol" ] || { echo "no proto::VERSION" >&2; exit 1; }
out="$root/out/web"
page="$out/v$protocol"
rm -rf "$out"
mkdir -p "$page"
"$bindgen" --target web --no-typescript --out-dir "$page" \
    "$target/wasm32-unknown-unknown/$profile/paxon_web.wasm"
if command -v wasm-opt > /dev/null; then
    wasm-opt -O3 --all-features "$page/paxon_web_bg.wasm" -o "$page/small.wasm"
    mv "$page/small.wasm" "$page/paxon_web_bg.wasm"
fi
cp "$here/index.html" "$here/boot.js" "$here/page.css" "$root/LICENSE.md" "$page/"
cp "$root/resources/icons/paxon-128.png" "$page/paxon.png"
cp "$root/resources/fonts/IBMPlexMono-LICENSE.txt" "$root/resources/fonts/Selawik-LICENSE.txt" "$page/"
sed "s/@VERSION@/v$protocol/" "$here/newest.html" > "$out/index.html"
echo "location.replace('v$protocol/' + location.hash);" > "$out/newest.js"
tar -C "$out" --owner=0 --group=0 -czf "$root/out/paxon-web-$PAXON_RELEASE.tar.gz" .
ls -l "$page/paxon_web_bg.wasm"
echo "web: $out"
