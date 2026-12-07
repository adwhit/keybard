#!/usr/bin/env bash
# Check a built Keybard.app without launching it: layout, Info.plist,
# icon, signature, and that the binary is this version of keybard.
# Usage: packaging/verify-bundle.sh target/Keybard.app   (run by `just bundle`)
set -euo pipefail

app=${1:?usage: verify-bundle.sh path/to/Keybard.app}
plist="$app/Contents/Info.plist"
fail() { echo "verify-bundle: $*" >&2; exit 1; }
key() { plutil -extract "$1" raw -o - "$plist"; }

plutil -lint -s "$plist" || fail "Info.plist is malformed"

version=$(cargo pkgid | sed 's/.*[#@]//')
[[ $(key CFBundleShortVersionString) == "$version" ]] || fail "short version isn't $version"
[[ $(key CFBundleVersion) == "$version" ]] || fail "bundle version isn't $version"
[[ $(key CFBundleIdentifier) == local.keybard ]] || fail "unexpected bundle id"
[[ $(key CFBundlePackageType) == APPL ]] || fail "not an application bundle"

exe="$app/Contents/MacOS/$(key CFBundleExecutable)"
[[ -x $exe ]] || fail "missing executable $exe"
# --version exits before any window, audio or MIDI is opened.
[[ $("$exe" --version) == "keybard $version" ]] || fail "$exe is not keybard $version"

icns="$app/Contents/Resources/$(key CFBundleIconFile).icns"
[[ -f $icns ]] || fail "missing icon $icns"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
iconutil -c iconset "$icns" -o "$scratch/Keybard.iconset"
images=$(find "$scratch/Keybard.iconset" -name '*.png' | wc -l | tr -d ' ')
[[ $images == 10 ]] || fail "icon has $images sizes, expected 10"

codesign --verify --strict "$app" || fail "bad code signature"

echo "verified $app (keybard $version)"
