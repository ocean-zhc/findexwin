import AppKit
import Foundation
import Testing
import DiskIndexKit
@testable import FindexKit
@testable import DiskIndexModelSupport

@MainActor @Test func automaticShowsNamesBeforeContentAndMergesEvidence() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let model = fixture.model
    model.query = "delayed"
    model.start()
    try await eventually { !model.rows.isEmpty }
    #expect(model.searching)
    #expect(model.rows.first?.sources == [.name])
    try await eventually { !model.searching }
    let shared = try #require(model.rows.first { $0.name == "shared.swift" })
    #expect(model.rows.count == 3)
    #expect(shared.sources == [.name, .content])
    #expect(shared.size == 512)
    #expect(shared.matches.map(\.line) == [4])
    #expect(model.error == nil)
    await fixture.close()
}

@MainActor @Test func automaticUsesIndependentPagesAndSharedFilters() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let model = fixture.model
    model.query = "needle"
    model.filters.scope = "/tmp/scope with spaces"
    model.filters.ext = "swift"
    model.filters.mtime = "<7d"
    model.filters.git = "modified"
    model.filters.hideIgnored = true
    model.start()
    try await eventually { !model.searching }
    #expect(model.next != nil)
    model.loadMore()
    try await eventually { !model.searching }
    #expect(model.next == nil)
    let shared = try #require(model.rows.first { $0.name == "shared.swift" })
    #expect(shared.matches.map(\.line) == [4, 8])
    #expect(shared.sources == [.name, .content])
    #expect(model.rows.filter { $0.name == "shared.swift" }.count == 1)
    let requests = try fixture.requests().filter { ["search", "grep"].contains($0["op"] as? String ?? "") }
    let names = requests.filter { $0["op"] as? String == "search" }
    let contents = requests.filter { $0["op"] as? String == "grep" }
    #expect(names.compactMap { $0["offset"] as? Int } == [0, 17])
    #expect(contents.compactMap { $0["offset"] as? Int } == [0, 29])
    #expect(contents.allSatisfy { $0["pattern"] as? String == "needle" && $0["q"] as? String == " git:modified" })
    #expect(contents.allSatisfy { $0["boost"] == nil && $0["mode"] as? String == "literal" })
    #expect(requests.allSatisfy { $0["in"] as? String == "/tmp/scope with spaces" && $0["ext"] as? String == "swift"
        && $0["mtime"] as? String == "<7d" && $0["ignored"] as? Bool == false })
    await fixture.close()
}

@MainActor @Test(arguments: ["fail-content", "fail-names"])
func oneLaneFailurePreservesOtherResults(query: String) async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let model = fixture.model
    model.query = query
    model.start()
    try await eventually { !model.searching }
    #expect(!model.rows.isEmpty)
    #expect(model.error?.contains("intentional failure") == true)
    let expected: Set<DiskIndexMatchSource> = query == "fail-content" ? [.name] : [.content]
    #expect(model.rows.allSatisfy { $0.sources == expected })
    await fixture.close()
}

@MainActor @Test func newerQueryDiscardsBothOlderLanes() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let model = fixture.model
    model.query = "slow"
    model.start()
    try await Task.sleep(for: .milliseconds(80))
    model.query = "fresh"
    try await eventually { !model.searching }
    #expect(!model.rows.isEmpty)
    #expect(model.rows.allSatisfy { $0.path.contains("/fresh/") })
    #expect(model.rows.first?.sources == [.name, .content])
    await fixture.close()
}

@MainActor @Test func automaticEmptyQueryNeverListsTheScope() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let model = fixture.model
    model.filters.scope = "/tmp"
    model.start()
    try await eventually { !model.checkingStatus }
    #expect(model.isAutomatic)
    #expect(!model.canSearch)
    #expect(model.rows.isEmpty)
    #expect(try fixture.requests().allSatisfy { $0["op"] as? String == "status" })
    await fixture.close()
}

@MainActor @Test(arguments: ["sym:needle", "grep:needle"])
func queryModeLabelsActualReturnedEvidence(query: String) async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let model = fixture.model
    model.mode = .query
    model.query = query
    model.start()
    try await eventually { !model.searching }
    let expected: Set<DiskIndexMatchSource> = query.hasPrefix("sym:") ? [.symbol] : [.content]
    #expect(!model.rows.isEmpty)
    #expect(model.rows.allSatisfy { $0.sources == expected })
    await fixture.close()
}

@MainActor private func eventually(_ predicate: () -> Bool) async throws {
    for _ in 0..<200 {
        if predicate() { return }
        try await Task.sleep(for: .milliseconds(15))
    }
    Issue.record("The model did not settle within 3 seconds")
}

@MainActor private struct ModelFixture {
    let directory: URL
    let model: DiskIndexModel
    let clients: [DiskIndexClient]

    init() throws {
        directory = FileManager.default.temporaryDirectory.appendingPathComponent("DiskIndexModelTests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let executable = directory.appendingPathComponent("findex-index")
        try Self.script.write(to: executable, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: executable.path)
        clients = (0..<3).map { _ in DiskIndexClient(executableURL: executable) }
        model = DiskIndexModel(client: clients[0], contentClient: clients[1], statusClient: clients[2])
    }

    func close() async {
        model.stop()
        for client in clients { await client.close() }
    }
    func remove() { try? FileManager.default.removeItem(at: directory) }
    func requests() throws -> [[String: Any]] {
        let text = try String(contentsOf: directory.appendingPathComponent("requests.jsonl"), encoding: .utf8)
        return try text.split(separator: "\n").map {
            try #require(JSONSerialization.jsonObject(with: Data($0.utf8)) as? [String: Any])
        }
    }

    static let script = #"""
    #!/usr/bin/python3
    import json, os, sys, time
    log = os.path.join(os.path.dirname(sys.argv[0]), "requests.jsonl")
    for line in sys.stdin:
        request = json.loads(line)
        with open(log, "a") as stream: stream.write(line)
        op = request["op"]
        query = request.get("pattern") or request.get("q", "").split(" git:")[0]
        offset = request.get("offset", 0)
        content = op == "grep" or query.startswith(("sym:", "grep:"))
        if query == "slow" or (query == "delayed" and content): time.sleep(.6)
        response = {"ok": True, "id": request["id"], "took_us": 42}
        if op == "status": response.update(entries=100, content_docs=20, content_pending=0)
        elif (query == "fail-content" and content) or (query == "fail-names" and not content):
            response.update(ok=False, error="intentional failure")
        elif content:
            response["files"] = [{"path": "/tmp/" + query + "/shared.swift", "matches": [
                {"line": 8 if offset else 4, "text": "needle", "col": 0, "ranges": [[0,6]], "before": ["before"], "after": ["after"]}]},
                {"path": "/tmp/" + query + ("/content-page.swift" if offset else "/content.swift"), "matches": [
                {"line": 1, "text": "needle", "col": 0, "ranges": [[0,6]]}]}]
            if not offset: response["next"] = 29
        else:
            response["hits"] = [{"path": "/tmp/" + query + "/" + name, "kind": "file", "size": 512, "mtime": 100, "score": 10}
                for name in ["shared.swift", "name-page.swift" if offset else "name.swift"]]
            if not offset: response["next"] = 17
        print(json.dumps(response), flush=True)
    """#
}

@MainActor @Test func contentModeIncludesOCRWithoutStartingTheEncoder() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let engine = Engine()
    engine.hits = [ocrHit("/tmp/notice.png")]
    let session = SearchSession(engine: engine, files: fixture.model)
    session.query = "不养宠物"
    session.setMode(.content)
    session.activate(.window)
    defer { session.deactivate(.window) }
    try await eventually { session.search.hasResults }
    let notice = try #require(session.results.first { $0.id == "/tmp/notice.png" })
    #expect(notice.sources == [.content])
    #expect(notice.semantic?.segment == .ocr)
    #expect(engine.queries.map(\.text) == ["不养宠物"])
    #expect(engine.queries.allSatisfy { $0.contentOnly })
    #expect(engine.prewarms == 0 && engine.encodes == 0)
    await fixture.close()
}

@MainActor @Test func switchingToNamesDiscardsAnUnfinishedOCRSearch() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let engine = Engine()
    engine.hits = [ocrHit("/tmp/notice.png")]
    engine.delay = .milliseconds(250)
    let session = SearchSession(engine: engine, files: fixture.model)
    session.query = "不养宠物"
    session.setMode(.content)
    session.activate(.window)
    defer { session.deactivate(.window) }
    try await eventually { !engine.queries.isEmpty }
    session.setMode(.names)
    try await Task.sleep(for: .milliseconds(350))
    #expect(session.results.allSatisfy { $0.id != "/tmp/notice.png" })
    #expect(!session.search.searching)
    #expect(engine.encodes == 0)
    await fixture.close()
}

@MainActor @Test func newerContentQueryCannotShowOlderOCRResults() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let engine = Engine()
    engine.hits = [ocrHit("/tmp/old.png")]
    engine.delay = .milliseconds(250)
    let session = SearchSession(engine: engine, files: fixture.model)
    session.query = "old"
    session.setMode(.content)
    session.activate(.panel)
    defer { session.deactivate(.panel) }
    try await eventually { !engine.queries.isEmpty }
    engine.hits = [ocrHit("/tmp/new.png")]
    session.query = "new"
    try await eventually { session.search.hasResults }
    #expect(session.results.contains { $0.id == "/tmp/new.png" })
    #expect(session.results.allSatisfy { $0.id != "/tmp/old.png" })
    #expect(engine.encodes == 0)
    await fixture.close()
}

@MainActor private func ocrHit(_ path: String) -> SearchHit {
    SearchHit(path: path, kind: .image, score: 2, z: nil, cosine: nil, keywordRank: 1,
              segment: .ocr, segmentID: 1, loc: nil, locEnd: nil, excerpt: "不养宠物",
              modified: 1_800_000_000, size: 100, info: ["ocr_chars": "4"])
}

@MainActor @Test func meaningModeUsesSemanticEngineWithoutDiskIndexLanes() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let engine = Engine()
    let semanticHit = SearchHit(path: "/project/sunset.png", kind: .image, score: 3, z: 3.2, cosine: 0.8,
                                keywordRank: nil, segment: .image, segmentID: 1, loc: nil, locEnd: nil,
                                excerpt: nil, modified: 1_800_000_000, size: 100, info: [:])
    engine.hits = [semanticHit, ocrHit("/project/keyword-only.png")]
    let session = SearchSession(engine: engine, files: fixture.model)
    session.files.filters.scope = "/project"
    session.files.filters.git = "modified"
    session.files.filters.hideIgnored = true
    session.setMode(.meaning)
    session.query = "海边的日落"
    session.activate(.window)
    defer { session.deactivate(.window) }
    try await eventually { session.search.hasResults && !fixture.model.checkingStatus }
    #expect(!fixture.model.canSearch)
    #expect(session.results.map(\.id) == ["/project/sunset.png"])
    #expect(session.results.first?.sources == [.meaning])
    #expect(engine.encodes > 0)
    #expect(engine.queries.allSatisfy { !$0.contentOnly })
    #expect(try fixture.requests().allSatisfy { $0["op"] as? String == "status" })
    await fixture.close()
}

@MainActor @Test func recentSearchesRecordOnlyOnResultActionsAndDisplayTopThree() async throws {
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let suite = "Findex.RecentSearchesTests.\(UUID().uuidString)"
    let defaults = try #require(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let pasteboard = NSPasteboard.withUniqueName()
    defer { pasteboard.releaseGlobally() }

    let engine = Engine()
    engine.hits = [ocrHit("/tmp/invoice.png")]
    let session = SearchSession(engine: engine, files: fixture.model, defaults: defaults)
    session.activate(.window)
    defer { session.deactivate(.window) }

    // Typing, searching, and selecting alone must not record a recent search.
    session.query = "未操作的关键词"
    try await eventually { session.search.hasResults }
    let firstRow = try #require(session.results.first)
    session.select(firstRow)
    session.move(by: 1)
    #expect(session.recentSearches.isEmpty)
    #expect(session.displayedRecentSearches.isEmpty)

    // Blank queries (e.g. browsing Recent files mode) must not be recorded.
    session.query = "   "
    session.open(firstRow)
    #expect(session.recentSearches.isEmpty)

    // Open, reveal, copy, and preview each record the trimmed query, deduplicating most-recent-first.
    session.query = "  发票  "
    session.open(firstRow)
    #expect(session.displayedRecentSearches == ["发票"])

    session.query = "海边的日落"
    session.reveal(firstRow)
    #expect(session.displayedRecentSearches == ["海边的日落", "发票"])

    session.query = "季度合同"
    session.copy(firstRow, pathOnly: true, to: pasteboard)
    #expect(pasteboard.string(forType: .string) == "/tmp/invoice.png")
    #expect(session.displayedRecentSearches == ["季度合同", "海边的日落", "发票"])

    session.query = "架构设计图"
    session.recordRecentSearch()
    #expect(session.displayedRecentSearches == ["架构设计图", "季度合同", "海边的日落"])
    #expect(session.recentSearches == ["架构设计图", "季度合同", "海边的日落", "发票"])

    // Re-acting on an earlier query moves it back to the front without duplicating it.
    session.query = "发票"
    session.open(firstRow)
    #expect(session.displayedRecentSearches == ["发票", "架构设计图", "季度合同"])

    // Persists across launches and supports item removal / clearing.
    let reloaded = SearchSession(engine: Engine(), files: fixture.model, defaults: defaults)
    #expect(reloaded.displayedRecentSearches == ["发票", "架构设计图", "季度合同"])

    reloaded.removeRecentSearch("架构设计图")
    #expect(reloaded.displayedRecentSearches == ["发票", "季度合同", "海边的日落"])

    reloaded.clearRecentSearches()
    #expect(reloaded.displayedRecentSearches.isEmpty)
    #expect(SearchSession(engine: Engine(), files: fixture.model, defaults: defaults).recentSearches.isEmpty)
    await fixture.close()
}

@MainActor @Test func openWithArrangesAppsDeduplicatesAndBuildsSubmenu() async throws {
    let pycharm = URL(fileURLWithPath: "/Applications/PyCharm.app")
    let vscode = URL(fileURLWithPath: "/Applications/Visual Studio Code.app")
    let sublime = URL(fileURLWithPath: "/Applications/Sublime Text.app")
    let sublimeMirror = URL(fileURLWithPath: "/Volumes/Mirror/Sublime Text.app")
    let python1 = URL(fileURLWithPath: "/Applications/Python 3.11/Python Launcher.app")
    let python2 = URL(fileURLWithPath: "/Applications/Python 3.12/Python Launcher.app")
    let selfApp = URL(fileURLWithPath: "/Applications/Findex.app")

    let catalog: [String: OpenWith.AppMetadata] = [
        pycharm.path: .init(canonical: pycharm, bundleIdentifier: "com.jetbrains.pycharm", name: "PyCharm", version: "2026.1"),
        vscode.path: .init(canonical: vscode, bundleIdentifier: "com.microsoft.VSCode", name: "Visual Studio Code", version: "1.99"),
        sublime.path: .init(canonical: sublime, bundleIdentifier: "com.sublimetext.4", name: "Sublime Text", version: "4"),
        sublimeMirror.path: .init(canonical: sublimeMirror, bundleIdentifier: "com.sublimetext.4", name: "Sublime Text", version: "4"),
        python1.path: .init(canonical: python1, bundleIdentifier: "org.python.launcher", name: "Python Launcher", version: "3.11"),
        python2.path: .init(canonical: python2, bundleIdentifier: "org.python.launcher", name: "Python Launcher", version: "3.12"),
        selfApp.path: .init(canonical: selfApp, bundleIdentifier: "com.findex.app", name: "Findex", version: "0.6.2"),
    ]

    let arranged = OpenWith.arrange(
        defaultApp: pycharm,
        candidates: [vscode, pycharm, sublime, sublimeMirror, selfApp, python2, python1],
        excludedBundleID: "com.findex.app",
        excludedURL: selfApp
    ) { catalog[$0.path]! }

    #expect(arranged.first?.name == "PyCharm")
    #expect(arranged.first?.isDefault == true)
    #expect(arranged.dropFirst().map(\.displayTitle) == [
        "Python Launcher (3.11)",
        "Python Launcher (3.12)",
        "Sublime Text",
        "Visual Studio Code",
    ])

    #expect(OpenWith.isTextOrConfigLike(URL(fileURLWithPath: "/tmp/settings(4).xml")))
    #expect(OpenWith.isTextOrConfigLike(URL(fileURLWithPath: "/tmp/app.conf")))
    #expect(OpenWith.isTextOrConfigLike(URL(fileURLWithPath: "/tmp/LICENSE")))
    #expect(!OpenWith.isTextOrConfigLike(URL(fileURLWithPath: "/tmp/photo.png")))
    #expect(!OpenWith.isTextOrConfigLike(URL(fileURLWithPath: "/tmp/report.pdf")))
    #expect(!OpenWith.isTextOrConfigLike(URL(fileURLWithPath: "/tmp/report.docx")))

    var chosenApp: URL?
    let sampleXML = FileManager.default.temporaryDirectory
        .appendingPathComponent("findex-openwith-\(UUID().uuidString).xml")
    try Data("<root/>".utf8).write(to: sampleXML)
    defer { try? FileManager.default.removeItem(at: sampleXML) }
    let item = OpenWith.menuItem(for: sampleXML, in: nil) { chosenApp = $0 }
    let submenu = try #require(item.submenu)
    submenu.delegate?.menuNeedsUpdate?(submenu)
    #expect(!submenu.items.isEmpty)
    #expect(item.image != nil)
    #expect(submenu.items.first?.image != nil)
    #expect(submenu.items.last?.image != nil)
    let applicableSelector = NSSelectorFromString("_applicableImage")
    if item.responds(to: applicableSelector) {
        #expect(item.perform(applicableSelector)?.takeUnretainedValue() != nil)
        #expect(submenu.items.first?.perform(applicableSelector)?.takeUnretainedValue() != nil)
        #expect(submenu.items.last?.perform(applicableSelector)?.takeUnretainedValue() != nil)
    }
    #expect(submenu.items.last?.action != nil)
    if let firstAppItem = submenu.items.first, let action = firstAppItem.action {
        _ = firstAppItem.target?.perform(action)
        #expect(chosenApp != nil)
    }

    // Opening via Open With also records the current search query into recent searches.
    let fixture = try ModelFixture()
    defer { fixture.remove() }
    let suite = "Findex.OpenWithSessionTests.\(UUID().uuidString)"
    let defaults = try #require(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let session = SearchSession(engine: Engine(), files: fixture.model, defaults: defaults)
    session.query = "setting(4"
    session.open(URL(fileURLWithPath: "/tmp/settings(4).xml"), withApplicationAt: vscode)
    #expect(session.displayedRecentSearches == ["setting(4"])
    await fixture.close()
}
