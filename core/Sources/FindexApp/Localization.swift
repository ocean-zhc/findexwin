import Foundation
import Observation

nonisolated enum AppLanguage: String, CaseIterable, Identifiable, Sendable {
    case english = "en"
    case simplifiedChinese = "zh-Hans"

    var id: Self { self }
    var title: String { self == .english ? "English" : "简体中文" }
    var locale: Locale { Locale(identifier: rawValue) }
}

extension Notification.Name {
    nonisolated static let appLanguageChanged = Notification.Name("Findex.appLanguageChanged")
}

/// The selected language is independent of macOS's language; English remains the first-launch default.
@Observable
nonisolated final class Localization: @unchecked Sendable {
    static let shared = Localization(defaults: AppSettings.defaults)
    static let preferenceKey = "appLanguage"
    private static let tables = ["Common", "Settings", "Search", "Interface"]
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let lock = NSLock()
    @ObservationIgnored private var storedLanguage: AppLanguage
    @ObservationIgnored private let bundles: [AppLanguage: Bundle]

    init(defaults: UserDefaults, bundle: Bundle? = nil) {
        self.defaults = defaults
        storedLanguage = AppLanguage(rawValue: defaults.string(forKey: Self.preferenceKey) ?? "") ?? .english
        let bundle = bundle ?? Self.resourceBundle
        bundles = Dictionary(uniqueKeysWithValues: AppLanguage.allCases.map { language in
            // SwiftPM's native build lowercases lproj names; use the bundle's actual spelling.
            let localization = bundle.localizations.first { $0.caseInsensitiveCompare(language.rawValue) == .orderedSame }
                ?? language.rawValue
            let translated = bundle.url(forResource: localization, withExtension: "lproj").flatMap(Bundle.init(url:))
            return (language, translated ?? bundle)
        })
    }

    static var resourceBundle: Bundle {
        // SwiftPM's executable accessor looks beside the binary; packaged apps put resources in Contents/Resources.
        if let url = Bundle.main.resourceURL?.appendingPathComponent("FindexCore_FindexApp.bundle"),
           let bundle = Bundle(url: url) { return bundle }
        return .module
    }

    var language: AppLanguage {
        access(keyPath: \.language)
        return lock.withLock { storedLanguage }
    }

    var locale: Locale { language.locale }

    @MainActor func setLanguage(_ language: AppLanguage) {
        guard self.language != language else { return }
        withMutation(keyPath: \.language) { lock.withLock { storedLanguage = language } }
        defaults.set(language.rawValue, forKey: Self.preferenceKey)
        NotificationCenter.default.post(name: .appLanguageChanged, object: self)
    }

    func string(_ value: String.LocalizationValue) -> String {
        let language = self.language
        let source = String(localized: value, table: "_SourceFallback", bundle: bundles[.english]!, locale: AppLanguage.english.locale)
        var english = source
        for table in Self.tables {
            let translated = String(localized: value, table: table, bundle: bundles[.english]!, locale: AppLanguage.english.locale)
            if translated != source { english = translated; break }
        }
        guard language != .english else { return english }
        let fallback = String(localized: value, table: "_SourceFallback", bundle: bundles[language]!, locale: language.locale)
        for table in Self.tables {
            let translated = String(localized: value, table: table, bundle: bundles[language]!, locale: language.locale)
            if translated != fallback { return translated }
        }
        return english
    }

    func text(_ key: String) -> String { string(String.LocalizationValue(stringLiteral: key)) }
}

/// Literal/interpolated UI text. Interpolation preserves the localization key and typed format arguments.
nonisolated func L(_ value: String.LocalizationValue) -> String { Localization.shared.string(value) }

/// A stable key supplied dynamically, such as an enum title; user data must stay verbatim.
nonisolated func LT(_ key: String) -> String { Localization.shared.text(key) }
