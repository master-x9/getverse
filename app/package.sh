#!/bin/sh
set -eu
cd "$(dirname "$0")"
app=../Verse.app
plutil -lint Info.plist
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~"
cargo build --release --locked
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "${CARGO_TARGET_DIR:-target}/release/verse" "$app/Contents/MacOS/verse"
install -m 644 Info.plist "$app/Contents/Info.plist"
install -m 644 Verse.icns "$app/Contents/Resources/Verse.icns"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --deep --verbose=2 "$app"
