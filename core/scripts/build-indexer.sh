#!/bin/bash
# Build the file-search helper (macOS or Windows). stdout is its absolute path; build logs go to stderr.
# FINDEX_INDEX_SOURCE_DIR can point to another checkout; the default is this workspace's sibling indexer/.
# FINDEX_CARGO_MIRROR=rsproxy selects the sparse mirror for this build only.
# CARGO_NET_OFFLINE=true reuses dependencies already cached for the selected registry.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE="${FINDEX_INDEX_SOURCE_DIR:-$ROOT/../indexer}"
OS="$(uname -s)"

case "$OS" in
  Darwin)
    PLATFORM=macos
    ;;
  MINGW* | MSYS* | CYGWIN* | Windows_NT)
    PLATFORM=windows
    ;;
  *)
    echo "DiskIndex helper builds currently support macOS and Windows (detected: $OS)." >&2
    exit 1
    ;;
esac
if [[ ! -f "$SOURCE/Cargo.toml" || ! -f "$SOURCE/Cargo.lock" ]]; then
  echo "DiskIndex source is missing at $SOURCE. Keep indexer/ beside core/, or set FINDEX_INDEX_SOURCE_DIR to its checkout." >&2
  exit 1
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "Building DiskIndex requires Rust and Cargo. Install the Rust toolchain, then run this script again." >&2
  exit 1
fi

SOURCE="$(cd "$SOURCE" && pwd)"
CARGO=(cargo)
case "${FINDEX_CARGO_MIRROR:-crates-io}" in
  crates-io) ;;
  rsproxy)
    CARGO+=(--config 'source.crates-io.replace-with="findex-rsproxy"'
            --config 'source.findex-rsproxy.registry="sparse+https://rsproxy.cn/index/"')
    ;;
  *)
    echo "Unknown FINDEX_CARGO_MIRROR. Use crates-io (default) or rsproxy." >&2
    exit 1
    ;;
esac

if [[ "$PLATFORM" == macos ]]; then
  # Resolve Cargo configuration from Findex, not DiskIndex's benchmark-only target-cpu=native setting.
  cd "$ROOT"
  # Match Findex's deployment target, including when the build machine runs a newer macOS.
  MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}" \
    "${CARGO[@]}" build --manifest-path "$SOURCE/Cargo.toml" --release --locked --bin findex-index \
      --target-dir "$SOURCE/target" >&2
  BIN="$SOURCE/target/release/findex-index"
  if [[ ! -x "$BIN" ]]; then
    echo "DiskIndex build did not produce $BIN." >&2
    exit 1
  fi
else
  # Keep indexer/.cargo/config.toml active on Windows so MSVC links +crt-static.
  cd "$SOURCE"
  "${CARGO[@]}" build --manifest-path "$SOURCE/Cargo.toml" --release --locked --bin findex-index \
    --target-dir "$SOURCE/target" >&2
  BIN="$SOURCE/target/release/findex-index.exe"
  if [[ ! -f "$BIN" ]]; then
    echo "DiskIndex build did not produce $BIN." >&2
    exit 1
  fi
fi
printf '%s\n' "$BIN"
