#!/bin/bash
# Builds Findex.app (Liquid Glass Tauri shell + findex-index + findex-engine helpers)
# and packages it into an unsigned, unnotarized macOS .dmg installer.
# Output: build.noindex/release/Findex-<version>-<arch>.dmg
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(python3 -c 'import json; print(json.load(open("shell/src-tauri/tauri.conf.json"))["version"])')
ARCH=$(uname -m)
APP_NAME="Findex"
BUNDLE_ID="com.findex.shell"
APP="build.noindex/liquid-glass/$APP_NAME.app"
OUT="build.noindex/release"
DMG="$OUT/$APP_NAME-$VERSION-$ARCH.dmg"

echo "==> Building Liquid Glass SPA (shell/dist/)"
pnpm --dir shell/frontend run build

echo "==> Building release Rust Tauri shell (findex-shell with embedded dist)"
cargo build --release --features custom-protocol --manifest-path shell/src-tauri/Cargo.toml
SHELL_BIN="shell/src-tauri/target/release/findex-shell"
if [[ ! -x "$SHELL_BIN" ]]; then
  echo "Missing built binary: $SHELL_BIN" >&2
  exit 1
fi

INDEXER_BIN="../indexer/target/release/findex-index"
if [[ ! -x "$INDEXER_BIN" ]]; then
  echo "==> Building disk index helper (findex-index)"
  INDEXER_BIN="$(scripts/build-indexer.sh)"
fi

echo "==> Building Swift semantic helper (findex-engine)"
if [[ -z "${DEVELOPER_DIR:-}" && -d /Applications/Xcode.app ]]; then
  export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
fi
SWIFT_BUILD_ARGS=(-c release)
if [[ "$(xcode-select -p)" == */CommandLineTools && -z "${DEVELOPER_DIR:-}" ]]; then
  BUILD_SDK=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk
  if [[ ! -d "$BUILD_SDK" ]]; then
    echo "Command Line Tools require $BUILD_SDK (or full Xcode) to build findex-engine helper." >&2
    exit 1
  fi
  SWIFT_BUILD_ARGS+=(--build-system native --sdk "$BUILD_SDK")
fi

scripts/build-llama.sh
swift build "${SWIFT_BUILD_ARGS[@]}" --product findex-engine
BIN_DIR="$(swift build "${SWIFT_BUILD_ARGS[@]}" --show-bin-path)"
ENGINE_BIN="$BIN_DIR/findex-engine"
if [[ ! -x "$ENGINE_BIN" ]]; then
  echo "Missing built findex-engine helper: $ENGINE_BIN" >&2
  exit 1
fi

echo "==> Assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Helpers" "$APP/Contents/Resources" "$OUT"

cp "$SHELL_BIN" "$APP/Contents/MacOS/$APP_NAME"
cp "$INDEXER_BIN" "$APP/Contents/Helpers/findex-index"
cp "$ENGINE_BIN" "$APP/Contents/Helpers/findex-engine"
chmod +x "$APP/Contents/MacOS/$APP_NAME" "$APP/Contents/Helpers/findex-index" "$APP/Contents/Helpers/findex-engine"
# Strip local/debug symbols from the SwiftPM release helper before ad-hoc signing.
strip "$APP/Contents/Helpers/findex-engine"

cp shell/src-tauri/icons/icon.icns "$APP/Contents/Resources/icon.icns"
if [[ -f Resources/Acknowledgements.txt ]]; then
  cp Resources/Acknowledgements.txt "$APP/Contents/Resources/THIRD-PARTY-NOTICES.txt"
fi

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>Findex</string>
  <key>CFBundleExecutable</key>
  <string>Findex</string>
  <key>CFBundleIconFile</key>
  <string>icon.icns</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Findex</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>14.0</string>
  <key>NSPrincipalClass</key>
  <string>NSApplication</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key>
  <true/>
</dict>
</plist>
PLIST

echo "==> Ad-hoc signing $APP (no Developer ID certificate or notarization)"
codesign --force --sign - --identifier "${BUNDLE_ID}.engine" "$APP/Contents/Helpers/findex-engine"
codesign --force --sign - --identifier "${BUNDLE_ID}.index" "$APP/Contents/Helpers/findex-index"
codesign --force --sign - "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

echo "==> Creating unsigned DMG at $DMG"
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
ditto "$APP" "$STAGE/$APP_NAME.app"
ln -s /Applications "$STAGE/Applications"

rm -f "$DMG"
# ULMO (LZMA, macOS 10.15+; app requires 14.0+) compresses Mach-O binaries ~20-25% smaller than ULFO.
hdiutil create -quiet -volname "$APP_NAME" -srcfolder "$STAGE" -fs HFS+ -format ULMO -ov "$DMG"
hdiutil verify -quiet "$DMG"
echo "Packaged unsigned DMG: $DMG ($(du -h "$DMG" | cut -f1))"
echo "First launch on macOS: xattr -cr /Applications/$APP_NAME.app"
