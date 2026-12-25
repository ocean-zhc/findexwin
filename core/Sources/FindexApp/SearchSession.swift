import AppKit
import Observation

/// Both search surfaces use this session, including filters, paging and selection.
@Observable
final class SearchSession {
    enum Surface: Hashable { case panel, window }
    static let recentSearchesKey = "recentSearches"
    static let defaultRecentSearchCount = 3
    static let maxRecentSearches = 10

    let search: SearchModel
    let files: DiskIndexModel
    private(set) var recentSearches: [String]
    var kindFilter: CombinedResultKind? { didSet { if kindFilter != oldValue { resetSelection() } } }
    var sourceFilter: SearchMatchSource? { didSet { if sourceFilter != oldValue { resetSelection() } } }
    var selection: String?
    private(set) var navigated = false
    private(set) var revision = 0
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private var surfaces: Set<Surface> = []
    // Focusing the other window's field changes keyboard behavior, but must preserve the selected file.
    @ObservationIgnored private var followsTopResult = true

    init(engine: Engine, files: DiskIndexModel = DiskIndexModel(), defaults: UserDefaults = AppSettings.defaults) {
        search = SearchModel(engine: engine)
        self.files = files
        self.defaults = defaults
        recentSearches = Self.normalizedRecentSearches(defaults.stringArray(forKey: Self.recentSearchesKey) ?? [])
    }

    var displayedRecentSearches: [String] { Array(recentSearches.prefix(Self.defaultRecentSearchCount)) }

    var allResults: [CombinedSearchResult] {
        let semantic = usesIndex
            ? (files.mode == .meaning ? search.rows.filter(\.matchedMeaning) : search.rows)
            : []
        var effectiveFilters = files.filters
        if files.mode == .meaning {
            effectiveFilters.git = ""
            effectiveFilters.hideIgnored = false
        }
        return CombinedSearchResult.merge(semantic: semantic, files: files.rows)
            .filter { $0.accepts(filters: effectiveFilters) }
    }
    var results: [CombinedSearchResult] {
        allResults.filter { row in
            (kindFilter == nil || row.kind == kindFilter) && (sourceFilter == nil || row.sources.contains(sourceFilter!))
        }
    }
    var selectedResult: CombinedSearchResult? { results.first { $0.id == selection } ?? results.first }
    private var usesIndex: Bool { files.isAutomatic || files.mode == .meaning || files.mode == .content }
    var searching: Bool { files.searching || (usesIndex && search.searching) }
    var isActive: Bool { !surfaces.isEmpty }
    var query: String {
        get { search.query }
        set {
            guard newValue != query else { return }
            revision += 1
            resetSelection()
            search.query = newValue
            files.query = newValue
        }
    }

    func activate(_ surface: Surface) {
        guard surfaces.insert(surface).inserted else { return }
        files.start()
        search.contentOnly = files.mode == .content
        if usesIndex { search.start() }
    }

    func deactivate(_ surface: Surface) {
        surfaces.remove(surface)
        guard surfaces.isEmpty else { return }
        search.stop()
        files.stop()
    }

    func setMode(_ mode: DiskIndexMode) {
        guard files.mode != mode else { return }
        revision += 1
        search.stop()
        files.stop()
        files.query = query
        files.mode = mode
        search.contentOnly = mode == .content
        sourceFilter = nil
        resetSelection()
        if isActive {
            files.start()
            if usesIndex { search.start() }
        }
    }

    func select(_ row: CombinedSearchResult) {
        followsTopResult = false
        selection = row.id
        navigated = true
    }

    func move(by delta: Int) {
        let rows = results
        guard !rows.isEmpty else { return }
        let index = rows.firstIndex { $0.id == selection } ?? (delta > 0 ? -1 : rows.count)
        followsTopResult = false
        selection = rows[min(rows.count - 1, max(0, index + delta))].id
        navigated = true
    }

    func reconcileSelection() {
        let rows = results
        if (followsTopResult || !rows.contains(where: { $0.id == selection })), selection != rows.first?.id {
            selection = rows.first?.id
        }
    }

    private func resetSelection() {
        followsTopResult = true
        selection = nil
        editing()
    }

    func editing() { navigated = false; search.editing(); files.editing() }

    func recordRecentSearch() {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        var updated = recentSearches.filter { $0.caseInsensitiveCompare(trimmed) != .orderedSame }
        updated.insert(trimmed, at: 0)
        if updated.count > Self.maxRecentSearches {
            updated.removeSubrange(Self.maxRecentSearches...)
        }
        guard updated != recentSearches else { return }
        recentSearches = updated
        defaults.set(updated, forKey: Self.recentSearchesKey)
    }

    func removeRecentSearch(_ text: String) {
        let updated = recentSearches.filter { $0 != text }
        guard updated != recentSearches else { return }
        recentSearches = updated
        defaults.set(updated, forKey: Self.recentSearchesKey)
    }

    func clearRecentSearches() {
        guard !recentSearches.isEmpty else { return }
        recentSearches = []
        defaults.removeObject(forKey: Self.recentSearchesKey)
    }

    private static func normalizedRecentSearches(_ values: [String]) -> [String] {
        var result: [String] = []
        for raw in values {
            let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty,
                  !result.contains(where: { $0.caseInsensitiveCompare(trimmed) == .orderedSame }) else { continue }
            result.append(trimmed)
            if result.count == maxRecentSearches { break }
        }
        return result
    }

    func open(_ row: CombinedSearchResult) {
        recordRecentSearch()
        if let semantic = row.semantic {
            search.open(semantic)
            if !Opener.dryRun { files.recordOpen(row.url.path) }
        } else if let file = row.file {
            files.open(file)
        }
    }

    func open(_ row: CombinedSearchResult, withApplicationAt appURL: URL) {
        open(row.url, withApplicationAt: appURL)
    }

    func open(_ url: URL, withApplicationAt appURL: URL) {
        recordRecentSearch()
        guard !Opener.dryRun else { return }
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = true
        NSWorkspace.shared.open([url], withApplicationAt: appURL, configuration: configuration)
        files.recordOpen(url.path)
    }

    func open(_ row: DiskIndexRow, line: Int? = nil) {
        recordRecentSearch()
        files.open(row, line: line)
    }

    func reveal(_ row: CombinedSearchResult) { reveal(row.url) }

    func reveal(_ url: URL) {
        recordRecentSearch()
        if !Opener.dryRun { NSWorkspace.shared.activateFileViewerSelecting([url]) }
    }

    func copy(_ row: CombinedSearchResult, pathOnly: Bool = false, to pasteboard: NSPasteboard = .general) {
        copy(row.url, pathOnly: pathOnly, to: pasteboard)
    }

    func copy(_ url: URL, pathOnly: Bool = false, to pasteboard: NSPasteboard = .general) {
        recordRecentSearch()
        pasteboard.clearContents()
        if pathOnly { pasteboard.setString(url.path, forType: .string) }
        else { pasteboard.writeObjects([url as NSURL]) }
    }

    func refresh() {
        revision += 1
        resetSelection()
        files.run(immediate: true)
        files.refreshStatus()
        if usesIndex { search.refresh() }
    }
}
