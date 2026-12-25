import AppKit
import FindexKit
import Foundation
import Observation

/// Gets the model onto this Mac: ggml-org's two Q8_0 files from Hugging Face (865 MB), the text part first.
///
/// - Resumable: a file downloads into `<name>.partial`, and an interrupted download carries on from where it stopped
///   (an HTTP range), after a relaunch too.
/// - Checked: a finished file must have the exact size and SHA-256 in `ModelFiles` before it gets its real name, so a
///   file under its real name is always whole.
/// - Network problems retry by themselves (2 s, 5 s, 15 s, then every 30 s). A full disk, or a file that fails its
///   check twice, waits for the user (`start()` again).
/// - The folder is excluded from Time Machine: the files can always be downloaded again.
///
/// This is the app's only network use. It starts when onboarding's Get Started is clicked, or at launch when a set-up
/// app finds its model missing (an update that brings a new model). A file that's already in the Hugging Face cache
/// (`hf download`, llama.cpp users) is copied from there instead (an APFS clone: no time, no space), and checked the same.
/// So are files chosen by hand (`use`), for networks that block Hugging Face.
@Observable
final class ModelDownload {
    enum Phase: Equatable {
        case needed            // files missing, waiting for the go-ahead
        case downloading
        case verifying
        case retrying(String)  // a network problem: tries again by itself
        case failed(String)    // needs the user
        case ready
    }

    private(set) var phase: Phase
    /// Bytes on disk over both files, what earlier runs left included.
    private(set) var received: Int64 = 0
    private(set) var bytesPerSecond: Double = 0
    private(set) var source: ModelDownloadSource
    private(set) var customMirror: String
    private(set) var activeEndpoint: ModelDownloadEndpoint?
    let total = ModelFiles.totalBytes
    let folder: URL

    @ObservationIgnored var onReady: () -> Void = {}
    @ObservationIgnored private var fetcher: FileFetcher?
    @ObservationIgnored private var retryWork: DispatchWorkItem?
    @ObservationIgnored private var failuresInARow = 0
    @ObservationIgnored private var roundFailures = 0
    @ObservationIgnored private var activeSourceIndex = 0
    @ObservationIgnored private var failedChecks = 0
    @ObservationIgnored private var samples: [(time: Date, bytes: Int64)] = []
    @ObservationIgnored private var fileStarted = Date()
    @ObservationIgnored private var lastLogged = Date.distantPast
    @ObservationIgnored private var attempt = 0
    /// Files whose `.partial` was chosen by hand (`use`): one that fails its check says so rather than downloading.
    @ObservationIgnored private var chosen = Set<String>()
    private var failureText: (() -> String)?

    init(folder: URL, source: ModelDownloadSource = .auto, customMirror: String = "") {
        self.folder = folder
        self.source = source
        self.customMirror = customMirror
        phase = ModelFiles.missing(in: folder).isEmpty ? .ready : .needed
        received = bytesOnDisk()
    }

    var isReady: Bool { phase == .ready }
    var isActive: Bool {
        switch phase {
        case .downloading, .verifying, .retrying: true
        default: false
        }
    }
    var fraction: Double { min(1, Double(received) / Double(total)) }
    var secondsLeft: Double? {
        guard phase == .downloading, bytesPerSecond > 0 else { return nil }
        return Double(total - received) / bytesPerSecond
    }

    /// "42% · about 1 min left", "Checking the download…", "Waiting for the network…"
    var progressText: String {
        switch phase {
        case .needed: return L("Not downloaded yet")
        case .downloading:
            let percent = "\(Int((fraction * 100).rounded(.down)))%"
            guard let left = secondsLeft else { return percent }
            return left < 50 ? L("\(percent) · less than a minute left") : L("\(percent) · about \(roughDuration(left)) left")
        case .verifying: return L("Checking the download…")
        case .retrying: return L("Waiting for the network…")
        case .failed(let message): return failureText?() ?? Self.localizedDownloadError(message)
        case .ready: return L("Ready")
        }
    }

    private func fail(_ message: @escaping () -> String) {
        failureText = message
        phase = .failed(message())
    }

    private static func localizedDownloadError(_ message: String) -> String {
        if message == "The download couldn't resume" { return L("The download couldn't resume") }
        if message == "The download stopped early" { return L("The download stopped early") }
        let responsePrefix = "Hugging Face answered "
        if message.hasPrefix(responsePrefix), let status = Int(message.dropFirst(responsePrefix.count)) {
            return L("Hugging Face answered \(status)")
        }
        let savePrefix = "Can't save the model: "
        if message.hasPrefix(savePrefix) {
            return L("Can't save the model: \(String(message.dropFirst(savePrefix.count)))")
        }
        return LT(message)
    }

    /// Starts, resumes or retries; does nothing while it runs (waiting for the network included) or once it's done.
    func start() {
        switch phase {
        case .ready, .downloading, .verifying: return
        default: break
        }
        guard fetcher == nil else { return }   // one download at a time: two would write the same .partial
        retryWork?.cancel()
        failedChecks = 0
        next()
    }

    private func next() {
        guard let file = ModelFiles.missing(in: folder).first else {
            phase = .ready
            received = total
            log("model: ready in \(tildePath(folder.path))")
            onReady()
            return
        }
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            var folder = self.folder
            try folder.setResourceValues(values)
        } catch {
            fail { [folder] in L("Can't create \(tildePath(folder.path))") }
            log("model: can't create \(folder.path): \(error)")
            return
        }
        let needed = ModelFiles.missing(in: folder).reduce(0) { $0 + $1.bytes } - partialBytes(of: file) + 200_000_000
        if let free = freeSpace(), free < needed {
            fail { L("Needs \(bytes(needed)) free on this disk") }
            log("model: needs \(bytes(needed)) free, \(bytes(free)) is free")
            return
        }
        if let cached = ModelFiles.cachedCopy(of: file) {
            phase = .verifying
            let partial = folder.appendingPathComponent(file.name + ".partial")
            DispatchQueue.global(qos: .utility).async {
                try? FileManager.default.removeItem(at: partial)
                let copied = (try? FileManager.default.copyItem(at: cached, to: partial)) != nil
                DispatchQueue.main.async { [weak self] in
                    guard let self else { return }
                    log("model: \(file.name) " + (copied ? "copied from the Hugging Face cache"
                                                          : "is in the Hugging Face cache but couldn't be copied"))
                    if copied {
                        fileStarted = Date()
                        finished(file, .downloaded(partial))
                    } else {
                        download(file)
                    }
                }
            }
            return
        }
        download(file)
    }

    /// Updates the download source and restarts an unfinished download immediately.
    func setSource(_ newSource: ModelDownloadSource, customMirror newMirror: String) {
        let trimmed = newMirror.trimmingCharacters(in: .whitespacesAndNewlines)
        source = newSource
        customMirror = trimmed
        AppSettings.save(modelSource: newSource, mirrorURL: trimmed)
        activeSourceIndex = 0
        failuresInARow = 0
        roundFailures = 0
        guard phase != .ready else { return }
        if newSource == .custom && ModelFiles.downloadCandidates(source: .custom, customMirror: trimmed).isEmpty {
            fetcher?.cancel()
            fetcher = nil
            retryWork?.cancel()
            fail { L("Enter a valid custom mirror URL") }
            return
        }
        fetcher?.cancel()
        fetcher = nil
        attempt += 1
        retryWork?.cancel()
        phase = .needed
        start()
    }

    private func download(_ file: ModelFiles.File) {
        let candidates = ModelFiles.downloadCandidates(source: source, customMirror: customMirror)
        guard !candidates.isEmpty else {
            fail { L("Enter a valid custom mirror URL") }
            return
        }
        if activeSourceIndex >= candidates.count { activeSourceIndex = 0 }
        let endpoint = candidates[activeSourceIndex]
        guard let downloadURL = file.url(baseURL: endpoint.baseURL) else {
            fail { L("Enter a valid custom mirror URL") }
            return
        }
        activeEndpoint = endpoint
        let done = completedBytes()
        let resumeAt = partialBytes(of: file)
        log("model: downloading \(file.name) via \(endpoint.id) (\(endpoint.baseURL))" + (resumeAt > 0 ? " from \(bytes(resumeAt)) (resumed)" : ""))
        phase = .downloading
        fileStarted = Date()
        samples = []
        attempt += 1
        let current = attempt   // callbacks from an earlier attempt are ignored
        let responseTimeout: TimeInterval = candidates.count > 1 ? 12 : 25
        let fetcher = FileFetcher(
            file: file,
            folder: folder,
            url: downloadURL,
            responseTimeout: responseTimeout,
            progress: { [weak self] written in
                DispatchQueue.main.async { [weak self] in
                    guard let self, attempt == current else { return }
                    progress(done + written)
                }
            },
            waiting: { [weak self] in
                DispatchQueue.main.async { [weak self] in
                    guard let self, attempt == current else { return }
                    phase = .retrying("Waiting for a network connection")
                    log("model: waiting for a network connection")
                }
            },
            done: { [weak self] outcome in
                DispatchQueue.main.async { [weak self] in
                    guard let self, attempt == current else { return }
                    finished(file, outcome)
                }
            }
        )
        self.fetcher = fetcher
        fetcher.start()
    }

    private func progress(_ onDisk: Int64) {
        if phase != .downloading { phase = .downloading }
        if onDisk > received {
            failuresInARow = 0
            roundFailures = 0
        }   // bytes came: the link works again (a failure reports too)
        received = onDisk
        let now = Date()
        samples.append((now, onDisk))
        samples.removeAll { now.timeIntervalSince($0.time) > 6 }
        if let first = samples.first, now.timeIntervalSince(first.time) >= 1 {
            bytesPerSecond = Double(onDisk - first.bytes) / now.timeIntervalSince(first.time)
        }
        if now.timeIntervalSince(lastLogged) >= 10 {
            lastLogged = now
            log("model: \(progressText) (\(bytes(onDisk)) of \(bytes(total)), \(bytes(Int64(bytesPerSecond)))/s)")
        }
    }

    private func finished(_ file: ModelFiles.File, _ outcome: FileFetcher.Outcome) {
        fetcher = nil
        switch outcome {
        case .downloaded(let partial):
            let seconds = Date().timeIntervalSince(fileStarted)
            phase = .verifying
            let started = Date()
            DispatchQueue.global(qos: .utility).async { [folder] in
                let size = FileFetcher.size(of: partial)
                let hash = size == file.bytes ? try? ModelFiles.sha256(of: partial) : nil
                let good = hash == file.sha256
                if good {
                    let destination = folder.appendingPathComponent(file.name)
                    try? FileManager.default.removeItem(at: destination)
                    try? FileManager.default.moveItem(at: partial, to: destination)
                } else {
                    try? FileManager.default.removeItem(at: partial)
                }
                DispatchQueue.main.async { [weak self] in
                    guard let self else { return }
                    log("model: \(file.name) \(good ? "checked" : "FAILED its check (\(size) of \(file.bytes) bytes)") in \(ms(since: started)), downloaded in \(String(format: "%.1f s", seconds))")
                    if good {
                        chosen.remove(file.name)
                        next()
                    } else if chosen.remove(file.name) != nil {
                        // Chosen by hand: say so, rather than download what the network may block.
                        fail { L("The chosen \(file.name) isn't the right file") }
                    } else {
                        failedChecks += 1
                        received = bytesOnDisk()
                        if failedChecks >= 2 {
                            fail { L("The download was damaged twice. Try again later.") }
                        } else {
                            next()
                        }
                    }
                }
            }
        case .failed(let message, let retry):
            received = bytesOnDisk()
            bytesPerSecond = 0
            let candidates = ModelFiles.downloadCandidates(source: source, customMirror: customMirror)
            let canSwitch = candidates.count > 1
            roundFailures += 1
            let shouldSwitchNow = canSwitch && roundFailures < candidates.count
            guard retry || shouldSwitchNow else {
                fail { Self.localizedDownloadError(message) }
                log("model: stopped: \(message)")
                return
            }
            if canSwitch {
                activeSourceIndex = (activeSourceIndex + 1) % candidates.count
            }
            let delays: [Double] = [2, 5, 15, 30]
            let delay: Double
            if shouldSwitchNow {
                delay = 0
            } else {
                roundFailures = 0
                delay = delays[min(failuresInARow, delays.count - 1)]
                failuresInARow += 1
            }
            phase = .retrying(message)
            log("model: \(message.trimmingCharacters(in: CharacterSet(charactersIn: "."))); "
                + (shouldSwitchNow ? "switching mirror now" : "trying again in \(Int(delay)) s"))
            let work = DispatchWorkItem { [weak self] in
                guard let self, case .retrying = phase else { return }
                next()
            }
            retryWork = work
            DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
        }
    }

    // MARK: Files chosen by hand

    /// The model's two files, got some other way (on another network, from a mirror, a colleague's copy) where
    /// Hugging Face is blocked. Each goes where a download would put it (`<name>.partial`; an APFS clone when it can
    /// be) and is checked the same way, size and SHA-256, before it's used. A file counts by its size, and so by its
    /// name only at the right size (a smaller one would be taken for a download to resume). What's still missing
    /// afterwards downloads as usual.
    func use(_ urls: [URL]) {
        var picked: [(file: ModelFiles.File, url: URL)] = []
        var problem: () -> String = { L("Those aren't the model's files") }
        for url in urls {
            let size = FileFetcher.size(of: url)
            guard let file = ModelFiles.all.first(where: { $0.bytes == size }) else {
                if let named = ModelFiles.all.first(where: { $0.name == url.lastPathComponent }) {
                    problem = { L("The chosen \(named.name) is \(bytes(size)), not \(bytes(named.bytes))") }
                }
                continue
            }
            let wanted = ModelFiles.missing(in: folder).contains(file) && !picked.contains { $0.file == file }
            if wanted { picked.append((file, url)) }
        }
        guard !picked.isEmpty else {
            log("model: none of the chosen files is a model file (\(urls.map(\.lastPathComponent))): \(problem())")
            if phase != .ready, !isActive { fail(problem) }
            return
        }
        // What was downloading stops: these take its place (a stopped fetcher's callbacks are ignored).
        fetcher?.cancel()
        fetcher = nil
        attempt += 1
        retryWork?.cancel()
        phase = .verifying
        DispatchQueue.global(qos: .utility).async { [folder, picked] in
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            var copied: [String] = []
            for (file, url) in picked {
                let partial = folder.appendingPathComponent(file.name + ".partial")
                try? FileManager.default.removeItem(at: partial)
                if (try? FileManager.default.copyItem(at: url, to: partial)) != nil { copied.append(file.name) }
            }
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                log("model: chosen by hand: \(copied.joined(separator: ", "))")
                chosen.formUnion(copied)
                phase = .needed
                start()   // checks them, and downloads what's still missing
            }
        }
    }

    /// An open panel for `use`, as a sheet on `window` when there is one.
    func chooseFiles(for window: NSWindow?) {
        let panel = NSOpenPanel()
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = true
        panel.prompt = L("Use")
        panel.message = L("Choose the model files you downloaded: \(ModelFiles.all.map(\.name).joined(separator: ", ")).")
        let finish = { [weak self] (response: NSApplication.ModalResponse) in
            guard response == .OK else { return }
            self?.use(panel.urls)
        }
        if let window {
            panel.beginSheetModal(for: window, completionHandler: finish)
        } else {
            finish(panel.runModal())
        }
    }

    /// Where the two files download from (the pinned revision), one a line: uses the configured mirror.
    var currentLinks: String {
        ModelFiles.links(source: source, customMirror: customMirror)
    }

    /// Where the two files download from (the pinned revision), one a line: to fetch them on another network.
    static var links: String {
        ModelFiles.links()
    }

    // MARK: Disk

    private func partialBytes(of file: ModelFiles.File) -> Int64 {
        size(of: folder.appendingPathComponent(file.name + ".partial"))
    }

    private func completedBytes() -> Int64 {
        ModelFiles.all.filter { !ModelFiles.missing(in: folder).contains($0) }.reduce(0) { $0 + $1.bytes }
    }

    private func bytesOnDisk() -> Int64 {
        completedBytes() + ModelFiles.missing(in: folder).reduce(0) { $0 + min(partialBytes(of: $1), $1.bytes) }
    }

    private func size(of url: URL) -> Int64 {
        FileFetcher.size(of: url)
    }

    private func freeSpace() -> Int64? {
        var url = folder
        while !FileManager.default.fileExists(atPath: url.path), url.pathComponents.count > 1 {
            url.deleteLastPathComponent()
        }
        return try? url.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
            .volumeAvailableCapacityForImportantUsage
    }
}

/// "865 MB", "1.2 GB".
nonisolated func bytes(_ count: Int64) -> String {
    ByteCountFormatter.string(fromByteCount: count, countStyle: .file)
}

