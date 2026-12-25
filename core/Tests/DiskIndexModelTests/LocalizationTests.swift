import Foundation
import Observation
import Testing
@testable import DiskIndexModelSupport

@MainActor @Test func languageDefaultsToEnglishAndPersistsExplicitChoice() throws {
    let suite = "Findex.LocalizationTests.\(UUID().uuidString)"
    let defaults = try #require(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    defaults.set(["zh-Hans"], forKey: "AppleLanguages")
    let localization = Localization(defaults: defaults)
    #expect(localization.language == .english)
    #expect(localization.string("Settings…") == "Settings…")
    localization.setLanguage(.simplifiedChinese)
    #expect(localization.language == .simplifiedChinese)
    #expect(localization.string("Settings…") == "设置…")
    #expect(Localization(defaults: defaults).language == .simplifiedChinese)
    localization.setLanguage(.english)
    #expect(localization.string("Settings…") == "Settings…")
    #expect(Localization(defaults: defaults).language == .english)
    defaults.set("unknown-language", forKey: Localization.preferenceKey)
    #expect(Localization(defaults: defaults).language == .english)
}

@MainActor @Test func interpolationAndKeysFromAllTablesAreTranslated() throws {
    let suite = "Findex.LocalizationTests.\(UUID().uuidString)"
    let defaults = try #require(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let localization = Localization(defaults: defaults)
    #expect(localization.text("Git status: modified") == "Modified")
    localization.setLanguage(.simplifiedChinese)
    #expect(localization.text("Git status: modified") == "已修改")
    let shortcut = "⌘Space"
    #expect(localization.string("Another app is using \(shortcut)") == "其他应用正在使用 ⌘Space")
    #expect(localization.string("An unknown English message") == "An unknown English message")
    let userFile = "Settings / 房屋出租.png"
    #expect(localization.string("Another app is using \(userFile)").contains(userFile))
}

@MainActor @Test func localizedViewsObserveLanguageChanges() throws {
    let suite = "Findex.LocalizationTests.\(UUID().uuidString)"
    let defaults = try #require(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let localization = Localization(defaults: defaults)
    let changed = LocalizationChangeFlag()
    withObservationTracking {
        _ = localization.string("Settings…")
    } onChange: {
        changed.mark()
    }
    localization.setLanguage(.simplifiedChinese)
    #expect(changed.value)
    #expect(localization.string("Settings…") == "设置…")
}

private final class LocalizationChangeFlag: @unchecked Sendable {
    private let lock = NSLock()
    private var storage = false
    var value: Bool { lock.withLock { storage } }
    func mark() { lock.withLock { storage = true } }
}
