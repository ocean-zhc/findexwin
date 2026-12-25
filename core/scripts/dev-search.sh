#!/bin/bash
# Build and open the integrated search window with separate development settings and no model setup.
# Extra app arguments pass through, e.g. -debugDiskIndexMode content -debugQuery 'pub fn serve'.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "$(uname -s)" != Darwin ]]; then
  echo "This development launcher requires macOS." >&2
  exit 1
fi
if [[ ! -x ../indexer/target/release/findex-index ]]; then
  scripts/build-indexer.sh
fi

BUILD_ARGS=(--product FindexApp)
if [[ -z "${DEVELOPER_DIR:-}" && -d /Applications/Xcode.app ]]; then
  export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
fi
if [[ "$(xcode-select -p)" == */CommandLineTools && -z "${DEVELOPER_DIR:-}" ]]; then
  SDK=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk
  if [[ ! -d "$SDK" ]]; then
    echo "The Command Line Tools need the macOS 26.5 SDK for this UI build; otherwise select a full Xcode installation." >&2
    exit 1
  fi
  BUILD_ARGS+=(--build-system native --sdk "$SDK")
fi
swift build "${BUILD_ARGS[@]}"
BIN="$(swift build "${BUILD_ARGS[@]}" --show-bin-path)/FindexApp"

RUN_DIR="$PWD/.dev/integrated-search"
SUITE=com.findex.app.integrated-dev
mkdir -p "$RUN_DIR"
# Relaunch only a previous instance of this launcher, verified against its executable and settings suite.
if [[ -f "$RUN_DIR/pid" ]]; then
  previous="$(cat "$RUN_DIR/pid")"
  if [[ "$previous" =~ ^[0-9]+$ ]]; then
    command_line="$(ps -p "$previous" -o command= 2>/dev/null || true)"
    if [[ "$command_line" == "$BIN -defaultsSuite $SUITE "* ]]; then
      kill "$previous"
      for _ in {1..20}; do
        kill -0 "$previous" 2>/dev/null || break
        sleep 0.1
      done
      if kill -0 "$previous" 2>/dev/null; then
        echo "The previous development window is still closing. Run this command again after it closes." >&2
        exit 1
      fi
    fi
  fi
fi
printf '%s\n' "$$" > "$RUN_DIR/pid"
exec "$BIN" -defaultsSuite "$SUITE" \
  -indexDir "$RUN_DIR/index" -modelsDir "$RUN_DIR/models" \
  -roots "" -codeRoots "" -onboarded NO -hotkey none \
  -debugWindow disk-index -debugQuery "" "$@"
