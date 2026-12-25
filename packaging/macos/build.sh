#!/usr/bin/env bash
# Builds the macOS packages in out/:
#   Paxon-<version>-macos-<arch>.zip   Paxon.app, README.txt, LICENSE.md, IBMPlexMono-LICENSE.txt,
#                                      Selawik-LICENSE.txt
#   Paxon-<version>-macos-<arch>.dmg   Paxon.app as disk image (with --dmg): a window with the
#                                      app, a link to /Applications and an arrow between them,
#                                      laid out by dmgbuild (dmg-settings.py, dmg-background.py;
#                                      dmgbuild from PyPI, or $DMGBUILD)
# The bundle:
#   Paxon.app/Contents/Info.plist           (bundle ID app.paxon.Paxon, version from Cargo.toml)
#   Paxon.app/Contents/MacOS/paxon          the window, a small starter of libpaxon_nt.dylib
#   Paxon.app/Contents/MacOS/paxon-core     the core, which the window starts, or a LaunchAgent;
#                                           a small starter of libpaxon_nt.dylib too
#   Paxon.app/Contents/Frameworks/libpaxon_nt.dylib
#                                           the window and the core (forms, fonts and sounds
#                                           built in), once for both (crate paxon-shared)
#   Paxon.app/Contents/Library/LaunchAgents/app.paxon.core.plist
#                                           the core as the user's LaunchAgent
#   Paxon.app/Contents/Resources/paxon.icns (made from resources/icons with iconutil)
#   Paxon.app/Contents/Resources/           README.txt and the licenses as well
#
#   packaging/macos/build.sh [--no-build] [--universal] [--dmg]
#
# --universal builds for arm64 and x86_64 and joins them with lipo (needs both Rust targets:
# rustup target add aarch64-apple-darwin x86_64-apple-darwin).
#
# Signing and notarization, only when configured (otherwise skipped with a note):
#   MACOS_SIGN_IDENTITY   "Developer ID Application: <Name> (<TEAMID>)", a certificate in the
#                         keychain: codesign with hardened runtime and timestamp
#   MACOS_NOTARY_PROFILE  keychain profile for notarytool, stored once with
#                           xcrun notarytool store-credentials <profile> --apple-id <Apple ID> \
#                             --team-id <TEAMID>
#                         notarizes the zip (and the dmg) and staples the ticket to the bundle
#                         (and the dmg); needs MACOS_SIGN_IDENTITY
#   APPLE_API_KEY_FILE, APPLE_API_KEY_ID, APPLE_API_ISSUER
#                         instead of the profile: an App Store Connect API key (the .p8 file, its
#                         key ID and issuer ID), as the release workflow passes it
# Unsigned bundles run after right-click > Open (Gatekeeper asks once).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
. "$here/../version.sh"

build=1
universal=0
dmg=0
for a in "$@"; do
    case $a in
        --no-build) build=0 ;;
        --universal) universal=1 ;;
        --dmg) dmg=1 ;;
        *) echo "unknown option $a" >&2; exit 2 ;;
    esac
done

out="$root/out"
target="${CARGO_TARGET_DIR:-$root/target}"
# the two programs as starters of the shared library (paxon_base::shared)
shared=(-p paxon-shared --features paxon/shared,paxon-core/shared)
mkdir -p "$out/stage"
if [ $universal = 1 ]; then
    arch=universal
    if [ $build = 1 ]; then
        for t in aarch64-apple-darwin x86_64-apple-darwin; do
            cargo build --profile dist --locked -p paxon -p paxon-core "${shared[@]}" --target "$t" --manifest-path "$root/Cargo.toml"
        done
    fi
    exe="$out/stage/paxon-universal"
    core="$out/stage/paxon-core-universal"
    lib="$out/stage/libpaxon_nt-universal.dylib"
    lipo -create -output "$exe" "$target/aarch64-apple-darwin/dist/paxon" "$target/x86_64-apple-darwin/dist/paxon"
    lipo -create -output "$core" "$target/aarch64-apple-darwin/dist/paxon-core" "$target/x86_64-apple-darwin/dist/paxon-core"
    lipo -create -output "$lib" "$target/aarch64-apple-darwin/dist/libpaxon_nt.dylib" "$target/x86_64-apple-darwin/dist/libpaxon_nt.dylib"
else
    arch=$(uname -m)
    if [ $build = 1 ]; then
        cargo build --profile dist --locked -p paxon -p paxon-core "${shared[@]}" --manifest-path "$root/Cargo.toml"
    fi
    exe="$target/dist/paxon"
    core="$target/dist/paxon-core"
    lib="$target/dist/libpaxon_nt.dylib"
fi
[ -x "$exe" ] || { echo "missing $exe" >&2; exit 1; }
[ -x "$core" ] || { echo "missing $core" >&2; exit 1; }
[ -f "$lib" ] || { echo "missing $lib" >&2; exit 1; }

name="Paxon-$PAXON_RELEASE-macos-$arch"
stage="$out/stage/macos/$name"
app="$stage/Paxon.app"
rm -rf "$out/stage/macos"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$exe" "$app/Contents/MacOS/paxon"
install -m 755 "$core" "$app/Contents/MacOS/paxon-core"
mkdir -p "$app/Contents/Frameworks"
install -m 755 "$lib" "$app/Contents/Frameworks/libpaxon_nt.dylib"
mkdir -p "$app/Contents/Library/LaunchAgents"
install -m 644 "$here/app.paxon.core.plist" "$app/Contents/Library/LaunchAgents/"
plutil -lint "$app/Contents/Library/LaunchAgents/app.paxon.core.plist" >/dev/null
sed -e "s/@SHORT_VERSION@/$PAXON_PRODUCT/" -e "s/@BUILD@/$PAXON_BUILD/" "$here/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" >/dev/null
printf 'APPL????' > "$app/Contents/PkgInfo"

# Icon: iconset from the PNGs (pixel-art upscales of the program icon)
iconset="$out/stage/macos/paxon.iconset"
mkdir -p "$iconset"
icons="$root/resources/icons"
cp "$icons/paxon-16.png" "$iconset/icon_16x16.png"
cp "$icons/paxon-32.png" "$iconset/icon_16x16@2x.png"
cp "$icons/paxon-32.png" "$iconset/icon_32x32.png"
cp "$icons/paxon-64.png" "$iconset/icon_32x32@2x.png"
cp "$icons/paxon-128.png" "$iconset/icon_128x128.png"
cp "$icons/paxon-256.png" "$iconset/icon_128x128@2x.png"
cp "$icons/paxon-256.png" "$iconset/icon_256x256.png"
cp "$icons/paxon-512.png" "$iconset/icon_256x256@2x.png"
cp "$icons/paxon-512.png" "$iconset/icon_512x512.png"
iconutil -c icns -o "$app/Contents/Resources/paxon.icns" "$iconset"
rm -rf "$iconset"

install -m 644 "$root/LICENSE.md" "$root/resources/fonts/IBMPlexMono-LICENSE.txt" \
    "$root/resources/fonts/Selawik-LICENSE.txt" "$stage/"
sed "s/@VERSION@/$PAXON_DISPLAY/" "$here/../README.txt" > "$stage/README.txt"
# in the bundle too: the disk image shows the app alone
install -m 644 "$stage/LICENSE.md" "$stage/IBMPlexMono-LICENSE.txt" "$stage/Selawik-LICENSE.txt" \
    "$stage/README.txt" "$app/Contents/Resources/"

# Signing with the identity; without one ad hoc, which seals the bundle, so that Gatekeeper
# offers "Open Anyway" rather than calling a downloaded app damaged. The library and paxon-core
# are signed on their own first (nested code is signed before the bundle), paxon-core with the
# same entitlements: the soundmodem in the core records from the sound card. Both starters load
# the library signed by the same identity, as the hardened runtime requires.
if [ -n "${MACOS_SIGN_IDENTITY:-}" ]; then
    sign=(--force --options runtime --timestamp --sign "$MACOS_SIGN_IDENTITY")
else
    sign=(--force --sign -)
    echo "MACOS_SIGN_IDENTITY not set: Paxon.app is signed ad hoc only"
fi
codesign "${sign[@]}" "$app/Contents/Frameworks/libpaxon_nt.dylib"
codesign "${sign[@]}" --entitlements "$here/Paxon.entitlements" --identifier app.paxon.core \
    "$app/Contents/MacOS/paxon-core"
codesign "${sign[@]}" --entitlements "$here/Paxon.entitlements" "$app"
codesign --verify --strict --verbose=2 "$app"

zip="$out/$name.zip"
make_zip() {
    # ditto keeps the bundle's attributes; zip is what notarytool accepts too
    rm -f "$zip"
    ditto -c -k --keepParent "$stage" "$zip"
}
make_zip

notary=()
if [ -n "${MACOS_NOTARY_PROFILE:-}" ]; then
    notary=(--keychain-profile "$MACOS_NOTARY_PROFILE")
elif [ -n "${APPLE_API_KEY_FILE:-}" ]; then
    notary=(--key "$APPLE_API_KEY_FILE" --key-id "${APPLE_API_KEY_ID:?}" --issuer "${APPLE_API_ISSUER:?}")
fi
notarize() {
    local result="$out/stage/notarize.json" id status
    xcrun notarytool submit "$1" "${notary[@]}" --wait --timeout 30m --output-format json > "$result"
    id=$(plutil -extract id raw "$result")
    status=$(plutil -extract status raw "$result")
    echo "notarization $id of $(basename "$1"): $status"
    if [ "$status" != Accepted ]; then
        # Apple's log names each file it refused and why
        xcrun notarytool log "$id" "${notary[@]}" || true
        exit 1
    fi
}
if [ ${#notary[@]} -gt 0 ]; then
    [ -n "${MACOS_SIGN_IDENTITY:-}" ] || { echo "notarization needs MACOS_SIGN_IDENTITY" >&2; exit 1; }
    notarize "$zip"
    xcrun stapler staple "$app"
    make_zip
else
    echo "neither MACOS_NOTARY_PROFILE nor APPLE_API_KEY_FILE set: not notarized"
fi
echo "zip: $zip"

if [ $dmg = 1 ]; then
    image="$out/$name.dmg"
    rm -f "$image"
    dmgbuild=${DMGBUILD:-dmgbuild}
    command -v "$dmgbuild" >/dev/null || {
        echo "dmgbuild missing: python3 -m pip install dmgbuild (or set DMGBUILD)" >&2
        exit 1
    }
    # Paxon.app and a link to /Applications to drag it to, on the background
    "$dmgbuild" -s "$here/dmg-settings.py" -D app="$app" \
        -D background="$here/dmg-background.png" -D icon="$app/Contents/Resources/paxon.icns" \
        "Paxon $PAXON_MAJOR_MINOR" "$image"
    if [ -n "${MACOS_SIGN_IDENTITY:-}" ]; then
        codesign --force --timestamp --sign "$MACOS_SIGN_IDENTITY" "$image"
        if [ ${#notary[@]} -gt 0 ]; then
            notarize "$image"
            xcrun stapler staple "$image"
        fi
    fi
    echo "dmg: $image"
fi
