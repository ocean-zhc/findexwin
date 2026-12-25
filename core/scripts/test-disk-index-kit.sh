#!/bin/bash
# Test the Foundation-only bridge without downloading llama.cpp, Sparkle or model weights.
set -euo pipefail
repo_dir="$(cd "$(dirname "$0")/.." && pwd)"
test_dir="$(mktemp -d "${TMPDIR:-/tmp}/findex-disk-index-tests.XXXXXX")"
trap 'rm -rf "$test_dir"' EXIT
mkdir -p "$test_dir/Sources" "$test_dir/Tests"
ln -s "$repo_dir/Sources/DiskIndexKit" "$test_dir/Sources/DiskIndexKit"
ln -s "$repo_dir/Tests/DiskIndexKitTests" "$test_dir/Tests/DiskIndexKitTests"
cat > "$test_dir/Package.swift" <<'SWIFT'
// swift-tools-version: 6.2
import PackageDescription
let package = Package(
    name: "DiskIndexBridgeTests",
    platforms: [.macOS(.v14)],
    targets: [
        .target(name: "DiskIndexKit"),
        .testTarget(name: "DiskIndexKitTests", dependencies: ["DiskIndexKit"]),
    ]
)
SWIFT
compiler_flags=()
if command -v xcrun >/dev/null 2>&1; then
    swift_bin="$(xcrun --find swiftc)"
    macro_library="$(dirname "$(dirname "$swift_bin")")/lib/swift/host/plugins/testing/libTestingMacros.dylib"
    # Command Line Tools 6.4 can omit this shipped plugin from swiftbuild's dependency scan.
    if [[ "$swift_bin" == */CommandLineTools/* && -f "$macro_library" ]]; then
        compiler_flags=(-Xswiftc -load-plugin-library -Xswiftc "$macro_library")
    fi
fi
swift test --package-path "$test_dir" "${compiler_flags[@]}" "$@"
