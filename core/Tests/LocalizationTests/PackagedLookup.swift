import Foundation

// A packaged build must never need SwiftPM's development-machine fallback path.
extension Bundle {
    static var module: Bundle { fatalError("Packaged localization fell back to the build directory") }
}

nonisolated enum AppSettings {
    static var defaults: UserDefaults { .standard }
}

@MainActor @main struct PackagedLookup {
    static func main() throws {
        let suite = "Findex.PackagedLocalization.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        let localization = Localization(defaults: defaults)
        precondition(localization.string("Language") == "Language")
        localization.setLanguage(.simplifiedChinese)
        precondition(localization.string("Language") == "语言")
        precondition(localization.string("General") == "通用")
        precondition(localization.text("Git status: modified") == "已修改")
        localization.setLanguage(.english)
        precondition(localization.text("Git status: modified") == "Modified")
        print("PASS: packaged resource lookup without a SwiftPM build directory")
    }
}
