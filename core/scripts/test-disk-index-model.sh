#!/bin/bash
# Exercise the real observable search model and stdio clients without the embedding runtime.
set -euo pipefail
repo_dir="$(cd "$(dirname "$0")/.." && pwd)"
test_dir="$(mktemp -d "${TMPDIR:-/tmp}/findex-disk-index-model.XXXXXX")"
trap 'rm -rf "$test_dir"' EXIT
mkdir -p "$test_dir/Sources/DiskIndexModelSupport" "$test_dir/Tests"
ln -s "$repo_dir/Sources/DiskIndexKit" "$test_dir/Sources/DiskIndexKit"
ln -s "$repo_dir/Sources/FindexKit" "$test_dir/Sources/FindexKit"
ln -s "$repo_dir/Sources/FindexApp/DiskIndexModel.swift" "$test_dir/Sources/DiskIndexModelSupport/DiskIndexModel.swift"
ln -s "$repo_dir/Sources/FindexApp/Results.swift" "$test_dir/Sources/DiskIndexModelSupport/Results.swift"
ln -s "$repo_dir/Sources/FindexApp/CombinedSearchResult.swift" "$test_dir/Sources/DiskIndexModelSupport/CombinedSearchResult.swift"
ln -s "$repo_dir/Sources/FindexApp/SearchModel.swift" "$test_dir/Sources/DiskIndexModelSupport/SearchModel.swift"
ln -s "$repo_dir/Sources/FindexApp/SearchSession.swift" "$test_dir/Sources/DiskIndexModelSupport/SearchSession.swift"
ln -s "$repo_dir/Sources/FindexApp/OpenWith.swift" "$test_dir/Sources/DiskIndexModelSupport/OpenWith.swift"
ln -s "$repo_dir/Sources/FindexApp/Localization.swift" "$test_dir/Sources/DiskIndexModelSupport/Localization.swift"
ln -s "$repo_dir/Sources/FindexApp/Resources" "$test_dir/Sources/DiskIndexModelSupport/Resources"
ln -s "$repo_dir/Tests/DiskIndexModelTests" "$test_dir/Tests/DiskIndexModelTests"
cat > "$test_dir/Sources/DiskIndexModelSupport/AppStubs.swift" <<'SWIFT'
import AppKit
import FindexKit
nonisolated enum AppSettings {
    static var defaults: UserDefaults { UserDefaults(suiteName: "Findex.ModelTests.\(ProcessInfo.processInfo.processIdentifier)")! }
}
func tildePath(_ path: String) -> String { path }
func bytes(_ count: Int64) -> String { "\(count) bytes" }
enum Opener { static let dryRun = true }
struct CodeEditor {
    static let current = CodeEditor()
    func open(_ url: URL, line: Int) {}
}
enum SearchPhase { case codeHint, codeOff }
enum SearchPanelController { static let typingPause: Duration = .milliseconds(120) }
func log(_ message: String) {}
final class Engine {
    struct QueryVector: Sendable { let values: [Float]; let source: String }
    var hasCode = false
    var prewarms = 0
    var encodes = 0
    var queries: [(text: String, contentOnly: Bool)] = []
    var hits: [SearchHit] = []
    var delay: Duration = .zero
    func prewarm() { prewarms += 1 }
    func embedAhead(_ text: String, code: Bool = false) { encodes += 1 }
    func embedQuery(_ text: String, code: Bool = false) async -> QueryVector? { encodes += 1; return nil }
    func search(_ text: String, vector: QueryVector?, prefixLast: Bool, kinds: Set<FileKind>? = nil,
                limit: Int = 40, code: Bool = false, contentOnly: Bool = false) async -> [SearchHit] {
        queries.append((text, contentOnly))
        let result = hits
        try? await Task.sleep(for: delay)
        return result
    }
    func open(_ row: ResultRow) {}
}
SWIFT
cat > "$test_dir/Package.swift" <<'SWIFT'
// swift-tools-version: 6.2
import PackageDescription
let package = Package(
    name: "DiskIndexModelChecks",
    defaultLocalization: "en",
    platforms: [.macOS(.v14)],
    targets: [
        .target(name: "DiskIndexKit"),
        .target(name: "FindexKit"),
        .target(name: "DiskIndexModelSupport", dependencies: ["DiskIndexKit", "FindexKit"],
                resources: [.process("Resources")],
                swiftSettings: [.defaultIsolation(MainActor.self)]),
        .testTarget(name: "DiskIndexModelTests", dependencies: ["DiskIndexModelSupport", "DiskIndexKit", "FindexKit"]),
    ]
)
SWIFT
compiler_flags=()
if command -v xcrun >/dev/null 2>&1; then
    swift_bin="$(xcrun --find swiftc)"
    macro_library="$(dirname "$(dirname "$swift_bin")")/lib/swift/host/plugins/testing/libTestingMacros.dylib"
    if [[ "$swift_bin" == */CommandLineTools/* && -f "$macro_library" ]]; then
        compiler_flags=(-Xswiftc -load-plugin-library -Xswiftc "$macro_library")
    fi
fi
swift test --package-path "$test_dir" "${compiler_flags[@]}" "$@"
