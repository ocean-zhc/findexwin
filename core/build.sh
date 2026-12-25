#!/bin/bash
# Builds build.noindex/Findex.app (Swift native app + findex-engine + findex-index helpers)
# using local ad-hoc signing only (no Developer ID certificate or notarization required).
#
# Updates are disabled by default. FINDEX_UPDATES=1 opts into a custom HTTPS SPARKLE_FEED and SPARKLE_KEY.
# VERSION and BUILD_NUMBER override Info.plist values.
set -euo pipefail
cd "$(dirname "$0")"

APP_NAME=$(/usr/libexec/PlistBuddy -c "Print CFBundleName" Resources/Info.plist)
# ".noindex" keeps Spotlight (and the Apps list) from showing this staging copy.
APP="build.noindex/$APP_NAME.app"

# Reject unsafe update configuration before building dependencies or replacing a previous app bundle.
python3 scripts/configure-updates.py Resources/Info.plist --check

# Use full Xcode's toolchain when it's installed, even if xcode-select points at the Command Line Tools.
if [[ -z "${DEVELOPER_DIR:-}" && -d /Applications/Xcode.app ]]; then
  export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
fi
SWIFT_BUILD_ARGS=(-c release)
if [[ "$(xcode-select -p)" == */CommandLineTools && -z "${DEVELOPER_DIR:-}" ]]; then
  BUILD_SDK=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk
  if [[ ! -d "$BUILD_SDK" ]]; then
    echo "The Command Line Tools need the macOS 26.5 SDK for this UI build; otherwise select a full Xcode installation." >&2
    exit 1
  fi
  SWIFT_BUILD_ARGS+=(--build-system native --sdk "$BUILD_SDK")
fi

# Disk index helper supplies instant filename and indexed content search without the embedding model.
INDEXER_BIN="$(scripts/build-indexer.sh)"
# llama.cpp, the embedding runtime, linked into the helper (only rebuilt when its tag or patch changes).
scripts/build-llama.sh

# Build both executables: the app and the `findex-engine` semantic helper.
swift build "${SWIFT_BUILD_ARGS[@]}" --product FindexApp
swift build "${SWIFT_BUILD_ARGS[@]}" --product findex-engine
BIN_DIR="$(swift build "${SWIFT_BUILD_ARGS[@]}" --show-bin-path)"

ICON="Sources/FindexApp/Resources/Findex.icns"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Helpers" "$APP/Contents/Resources"
cp "$BIN_DIR/FindexApp" "$APP/Contents/MacOS/$APP_NAME"
cp "$BIN_DIR/findex-engine" "$APP/Contents/Helpers/findex-engine"
# Strip symbol tables from SwiftPM release binaries before ad-hoc signing.
strip "$APP/Contents/MacOS/$APP_NAME" "$APP/Contents/Helpers/findex-engine"
cp "$INDEXER_BIN" "$APP/Contents/Helpers/findex-index"
cp Resources/Info.plist "$APP/Contents/Info.plist"
ditto "$BIN_DIR/FindexCore_FindexApp.bundle" "$APP/Contents/Resources/FindexCore_FindexApp.bundle"
cp "$ICON" "$APP/Contents/Resources/Findex.icns"
cp Resources/Acknowledgements.txt "$APP/Contents/Resources/Acknowledgements.txt"

# Embed Sparkle framework (updates disabled by default; kept because FindexApp links it).
FW="$APP/Contents/Frameworks/Sparkle.framework"
mkdir -p "$APP/Contents/Frameworks"
ditto .build/artifacts/sparkle/Sparkle/Sparkle.xcframework/macos-arm64_x86_64/Sparkle.framework "$FW"
for part in XPCServices Headers PrivateHeaders Modules; do rm -rf "${FW:?}/$part" "${FW:?}/Versions/B/$part"; done

PLIST="$APP/Contents/Info.plist"
python3 scripts/configure-updates.py "$PLIST"
[[ -n "${VERSION:-}" ]] && /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$PLIST"
[[ -n "${BUILD_NUMBER:-}" ]] && /usr/libexec/PlistBuddy -c "Set :CFBundleVersion $BUILD_NUMBER" "$PLIST"

# Ad-hoc signing only (required by Apple Silicon to execute Mach-O binaries; no Apple certificate or notarization).
codesign --force --sign - "$APP/Contents/Helpers/findex-engine"
codesign --force --sign - "$APP/Contents/Helpers/findex-index"
for code in "$FW/Versions/B/Autoupdate" "$FW/Versions/B/Updater.app" "$FW"; do
  codesign --force --sign - "$code"
done
codesign --force --sign - --entitlements Resources/Findex.entitlements "$APP"
codesign --verify --deep --strict "$APP"
echo "Built ad-hoc signed $APP (unsigned / unnotarized open-source build)"
