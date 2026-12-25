import AppKit
import DiskIndexKit
import Observation

enum DiskIndexMode: String, CaseIterable, Identifiable {
    case automatic, meaning, names, content, regex, symbols, query, recent
    var id: Self { self }
    var title: String {
        switch self {
        case .automatic: L("Automatic")
        case .meaning: L("Meaning")
        case .names: L("Names")
        case .content: L("Content")
        case .regex: L("Regex")
        case .symbols: L("Symbols")
        case .query: L("Query")
        case .recent: L("Recent")
        }
    }
    var searchesContent: Bool { self == .content || self == .regex || self == .symbols }
    var placeholder: String {
        switch self {
        case .automatic: L("Search by name, content or meaning…")
        case .meaning: L("Describe it: “payment error screenshot”, “zebra in a video”…")
        case .names: L("Find a file or folder by name…")
        case .content: L("Find exact text inside files…")
        case .regex: L("Search inside files with a regular expression…")
        case .symbols: L("Find a symbol definition…")
        case .query: "ext:swift grep:search   ·   src/**/*.rs !test/"
        case .recent: L("Filter recently opened files by name…")
        }
    }
}

struct DiskIndexFilters: Equatable {
    var scope = ""
    var ext = ""
    var type = ""
    var kind = ""
    var size = ""
    var mtime = ""
    var git = ""
    var caseMode = "smart"
    var context = 2
    var boost = true
    var near = ""
    var hideIgnored = false
}

enum DiskIndexMatchSource: String, Hashable, CaseIterable {
    case name, content, symbol, recent, query
}

struct DiskIndexRow: Identifiable {
    let path: String
    let kind: String
    let size: UInt64?
    let modified: Date?
    let git: String?
    let matches: [DiskIndexMatch]
    let sources: Set<DiskIndexMatchSource>

    init(path: String, kind: String, size: UInt64?, modified: Date?, git: String?,
         matches: [DiskIndexMatch], sources: Set<DiskIndexMatchSource> = []) {
        self.path = path
        self.kind = kind
        self.size = size
        self.modified = modified
        self.git = git
        self.matches = matches
        self.sources = sources
    }

    static func merge(_ rows: [DiskIndexRow]) -> [DiskIndexRow] {
        var merged: [DiskIndexRow] = []
        var positions: [String: Int] = [:]
        for row in rows {
            guard let index = positions[row.path] else {
                positions[row.path] = merged.count
                merged.append(row)
                continue
            }
            let previous = merged[index]
            var matches = previous.matches
            for match in row.matches where !matches.contains(where: {
                $0.line == match.line && $0.text == match.text && $0.col == match.col
                    && $0.ranges == match.ranges && $0.isDefinition == match.isDefinition
                    && $0.before == match.before && $0.after == match.after
            }) { matches.append(match) }
            matches.sort { ($0.line, $0.col) < ($1.line, $1.col) }
            merged[index] = DiskIndexRow(path: row.path, kind: previous.size == nil && row.size != nil ? row.kind : previous.kind,
                                      size: previous.size ?? row.size, modified: previous.modified ?? row.modified,
                                      git: previous.git ?? row.git, matches: matches,
                                      sources: previous.sources.union(row.sources))
        }
        return merged
    }

    var id: String { path }
    var url: URL { URL(fileURLWithPath: path) }
    var name: String { url.lastPathComponent }
    var folder: String { tildePath(url.deletingLastPathComponent().path) }
}

/// DiskIndex owns its whole-disk index; its lifetime and results are independent of the embedding engine.
@Observable
final class DiskIndexModel {
    var query = "" { didSet { if query != oldValue { run() } } }
    var mode = DiskIndexMode.automatic { didSet { if mode != oldValue { run() } } }
    var filters = DiskIndexFilters() { didSet { if filters != oldValue { run() } } }
    var selection: String?
    var showsFilters = false
    var showsHelp = false
    var showsStatus = false
    var showsPreview = true
    private(set) var rows: [DiskIndexRow] = []
    private(set) var searching = false
    private(set) var error: String?
    private(set) var note: String?
    private(set) var next: Int?
    private(set) var tookUS: UInt64?
    private(set) var partial = false
    private(set) var contentPending = 0
    private(set) var status: DiskIndexResponse?
    private(set) var statusError: String?
    private(set) var checkingStatus = false
    private(set) var navigated = false
    private enum Lane: Hashable { case names, content, single }
    private struct LaneState {
        var rows: [DiskIndexRow] = []
        var next: Int?
        var error: String?
        var tookUS: UInt64?
        var partial = false
        var indexing = 0
        var loading = false
    }

    @ObservationIgnored private let client: DiskIndexClient
    @ObservationIgnored private let contentClient: DiskIndexClient
    @ObservationIgnored private let statusClient: DiskIndexClient
    @ObservationIgnored private var active = false
    @ObservationIgnored private var generation = 0
    @ObservationIgnored private var tasks: [Lane: Task<Void, Never>] = [:]
    @ObservationIgnored private var lanes: [Lane: LaneState] = [:]
    @ObservationIgnored private var statusTask: Task<Void, Never>?
    @ObservationIgnored private var noteTask: Task<Void, Never>?

    init(client: DiskIndexClient = DiskIndexClient(), contentClient: DiskIndexClient = DiskIndexClient(),
         statusClient: DiskIndexClient = DiskIndexClient()) {
        self.client = client
        self.contentClient = contentClient
        self.statusClient = statusClient
    }

    var isAutomatic: Bool { mode == .automatic }
    private var searchLanes: [Lane] { isAutomatic ? [.names, .content] : [.single] }
    var selectedRow: DiskIndexRow? { rows.first { $0.id == selection } }
    var canSearch: Bool {
        if isAutomatic { return !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        if mode == .meaning { return false }
        return mode == .recent || !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || (!mode.searchesContent && [filters.scope, filters.ext, filters.type, filters.kind,
                                         filters.size, filters.mtime, filters.git].contains { !$0.isEmpty })
    }
    var statusLine: String {
        if let statusError { return localizedDiskIndexMessage(statusError) }
        if let status {
            let pending = status.contentPending ?? 0
            return L("\((status.entries ?? 0).formatted()) names · \((status.contentDocs ?? 0).formatted()) text files")
                + (pending > 0 ? L(" · \(pending.formatted()) pending") : "")
        }
        return checkingStatus ? L("Starting DiskIndex…") : L("DiskIndex index")
    }
    var displayError: String? {
        error.map { message in
            message.components(separatedBy: "\n").map { line in
                if line.hasPrefix("Names: ") { return L("Names: \(localizedDiskIndexMessage(String(line.dropFirst(7))))") }
                if line.hasPrefix("Content: ") { return L("Content: \(localizedDiskIndexMessage(String(line.dropFirst(9))))") }
                return localizedDiskIndexMessage(line)
            }.joined(separator: "\n")
        }
    }

    private func localizedDiskIndexMessage(_ message: String) -> String {
        if message.hasPrefix("indexing:") { return L("Indexing: \(String(message.dropFirst(9)).trimmingCharacters(in: .whitespaces))") }
        if message.hasPrefix("Could not start DiskIndex: ") { return L("Could not start DiskIndex: \(String(message.dropFirst(25)))") }
        return LT(message)
    }

    var resultLine: String {
        if let note { return note }
        if searching { return rows.isEmpty ? L("Searching…") : L("\(rows.count.formatted()) results · searching…") }
        guard canSearch else {
            return checkingStatus || statusError != nil ? statusLine : L("Names and text, without an AI model")
        }
        var line = rows.count == 1 ? L("1 result") : L("\(rows.count.formatted()) results")
        if let tookUS { line += " · " + String(format: LT("%.2f ms"), Double(tookUS) / 1_000) }
        if partial { line += L(" · more matches may be available") }
        if contentPending > 0 { line += L(" · content is still indexing") }
        return line
    }

    func start() {
        guard !active else { return }
        active = true
        refreshStatus()
        run(immediate: true)
    }

    func stop() {
        active = false
        generation += 1
        tasks.values.forEach { $0.cancel() }
        tasks.removeAll()
        statusTask?.cancel()
        noteTask?.cancel()
        searching = false
        checkingStatus = false
    }

    func run(immediate: Bool = false) {
        generation += 1
        tasks.values.forEach { $0.cancel() }
        tasks.removeAll()
        searching = false
        rows = []
        selection = nil
        navigated = false
        next = nil
        error = nil
        note = nil
        partial = false
        contentPending = 0
        tookUS = nil
        lanes.removeAll()
        guard active, canSearch else { return }
        for lane in searchLanes { fetch(lane: lane, offset: 0, immediate: immediate) }
    }

    func loadMore() {
        guard active, next != nil, !searching else { return }
        for lane in searchLanes {
            if let offset = lanes[lane]?.next { fetch(lane: lane, offset: offset, immediate: true) }
        }
    }

    private func request(mode: DiskIndexMode, offset: Int) -> DiskIndexRequest {
        let typed = mode.searchesContent ? query : query.trimmingCharacters(in: .whitespacesAndNewlines)
        var request = DiskIndexRequest(op: mode == .recent ? "recent" : mode.searchesContent ? "grep" : "search")
        request.q = mode.searchesContent ? "" : typed
        if mode != .recent, !filters.git.isEmpty { request.q = (request.q ?? "") + " git:" + filters.git }
        if mode.searchesContent {
            request.pattern = typed
            request.mode = mode == .regex ? "regex" : mode == .symbols ? "symbol" : "literal"
        }
        // Always use offset paging, including query-mode grep, so `next` has the same meaning in every mode.
        request.offset = offset
        request.limit = mode == .query ? nil : 50
        request.scope = nonempty(filters.scope)
        request.ext = nonempty(filters.ext)
        request.type = nonempty(filters.type)
        request.kind = nonempty(filters.kind)
        request.size = nonempty(filters.size)
        request.mtime = nonempty(filters.mtime)
        request.caseMode = filters.caseMode
        request.context = filters.context
        request.perFile = 20
        request.defs = true
        request.git = true
        request.ignored = mode != .recent && filters.hideIgnored ? false : nil
        if !mode.searchesContent, mode != .recent {
            request.boost = filters.boost
            request.near = nonempty(filters.near)
        }
        return request
    }

    private func nonempty(_ text: String) -> String? {
        let value = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return value.isEmpty ? nil : value
    }

    private func fetch(lane: Lane, offset: Int, immediate: Bool) {
        let current = generation
        let mode = lane == .names ? DiskIndexMode.names : lane == .content ? .content : self.mode
        let request = request(mode: mode, offset: offset)
        let client = lane == .content ? contentClient : client
        lanes[lane, default: LaneState()].loading = true
        lanes[lane, default: LaneState()].error = nil
        updateResults()
        tasks[lane] = Task { [weak self, client] in
            do {
                if !immediate { try await Task.sleep(for: .milliseconds(180)) }
                try Task.checkCancellation()
                let answer = try await client.request(request)
                guard let self, active, current == generation, !Task.isCancelled else { return }
                let found: [DiskIndexRow]
                if let files = answer.files {
                    let symbolQuery = (request.q ?? "").range(of: #"(?:^|\s)(?:sym|symbol):"#,
                                                              options: .regularExpression) != nil
                    let source: DiskIndexMatchSource = mode == .symbols || symbolQuery ? .symbol : .content
                    found = files.map { DiskIndexRow(path: $0.path, kind: "file", size: nil, modified: nil,
                                                   git: $0.git, matches: $0.matches, sources: [source]) }
                } else {
                    let source: DiskIndexMatchSource = mode == .recent ? .recent : .name
                    found = (answer.hits ?? []).map {
                        DiskIndexRow(path: $0.path, kind: $0.kind, size: $0.size,
                                   modified: Date(timeIntervalSince1970: TimeInterval($0.mtime)),
                                   git: $0.git, matches: [], sources: [source])
                    }
                }
                var state = lanes[lane] ?? LaneState()
                state.rows = DiskIndexRow.merge(state.rows + found)
                state.next = answer.next.flatMap { $0 > offset ? $0 : nil }
                state.tookUS = answer.tookUS
                state.partial = answer.complete == false
                state.indexing = answer.indexing ?? 0
                state.loading = false
                lanes[lane] = state
                tasks.removeValue(forKey: lane)
                updateResults()
            } catch is CancellationError {
                // A newer edit or a closed window owns the UI now.
            } catch {
                guard let self, active, current == generation, !Task.isCancelled else { return }
                lanes[lane, default: LaneState()].error = error.localizedDescription
                lanes[lane, default: LaneState()].loading = false
                tasks.removeValue(forKey: lane)
                updateResults()
            }
        }
    }

    private func updateResults() {
        let ordered = searchLanes.map { lanes[$0]?.rows ?? [] }
        let count = ordered.map(\.count).max() ?? 0
        rows = DiskIndexRow.merge((0..<count).flatMap { index in
            ordered.compactMap { index < $0.count ? $0[index] : nil }
        })
        searching = lanes.values.contains { $0.loading }
        // Each lane owns its offset. This is only the UI's "more available" marker.
        next = lanes.values.contains { $0.next != nil } ? 1 : nil
        tookUS = lanes.values.compactMap(\.tookUS).max()
        partial = lanes.values.contains { $0.partial }
        contentPending = lanes.values.map(\.indexing).max() ?? 0
        let errors = searchLanes.compactMap { lane -> String? in
            guard let message = lanes[lane]?.error else { return nil }
            guard isAutomatic else { return message }
            return (lane == .names ? "Names: " : "Content: ") + message
        }
        error = errors.isEmpty ? nil : errors.joined(separator: "\n")
        if selection == nil { selection = rows.first?.id }
    }

    func refreshStatus() {
        guard active else { return }
        statusTask?.cancel()
        checkingStatus = true
        statusTask = Task { [weak self, client = statusClient] in
            while !Task.isCancelled {
                let needsUpdate: Bool
                do {
                    let answer = try await client.request(DiskIndexRequest(op: "status"))
                    guard let self, active, !Task.isCancelled else { return }
                    let wasIndexing = statusError?.hasPrefix("indexing:") == true
                    status = answer
                    statusError = nil
                    checkingStatus = false
                    needsUpdate = (answer.contentPending ?? 0) > 0
                    let finishedContent = !needsUpdate && contentPending > 0
                    if finishedContent || (wasIndexing && lanes.values.contains { $0.error?.hasPrefix("indexing:") == true }) {
                        run(immediate: true)
                    }
                } catch {
                    guard let self, active, !Task.isCancelled else { return }
                    statusError = error.localizedDescription
                    checkingStatus = false
                    needsUpdate = error.localizedDescription.hasPrefix("indexing:")
                }
                guard needsUpdate else { return }
                do { try await Task.sleep(for: .seconds(3)) } catch { return }
            }
        }
    }

    func move(by delta: Int) {
        guard !rows.isEmpty else { return }
        let current = rows.firstIndex { $0.id == selection } ?? (delta > 0 ? -1 : rows.count)
        selection = rows[min(rows.count - 1, max(0, current + delta))].id
        navigated = true
    }

    func select(_ row: DiskIndexRow) {
        selection = row.id
        navigated = true
    }

    func editing() { navigated = false }

    func open(_ row: DiskIndexRow, line: Int? = nil) {
        guard FileManager.default.fileExists(atPath: row.path) else {
            error = L("This file is no longer available. Refresh the search to update the results.")
            return
        }
        if let line = line ?? row.matches.first?.line {
            CodeEditor.current.open(row.url, line: line)
        } else if !Opener.dryRun, !NSWorkspace.shared.open(row.url) {
            error = L("macOS could not open \(row.name).")
            return
        }
        guard !Opener.dryRun else { return }
        recordOpen(row.path)
    }

    func recordOpen(_ path: String) {
        Task { [weak self, client = statusClient] in
            var request = DiskIndexRequest(op: "open")
            request.path = path
            do { _ = try await client.request(request) }
            catch { self?.showNote(L("Opened; DiskIndex could not save it to Recent.")) }
        }
    }

    func reveal(_ row: DiskIndexRow) { NSWorkspace.shared.activateFileViewerSelecting([row.url]) }

    func copy(_ row: DiskIndexRow, pathOnly: Bool = false) {
        NSPasteboard.general.clearContents()
        if pathOnly { NSPasteboard.general.setString(row.path, forType: .string) }
        else { NSPasteboard.general.writeObjects([row.url as NSURL]) }
        showNote(pathOnly ? L("Path copied") : L("File copied"))
    }

    private func showNote(_ message: String) {
        noteTask?.cancel()
        note = message
        noteTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(3))
            if !Task.isCancelled { self?.note = nil }
        }
    }
}
