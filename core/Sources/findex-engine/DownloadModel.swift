import FindexKit
import Foundation

/// `findex-engine download-model [--to DIR] [--source auto|hf-mirror|huggingface|custom] [--mirror URL]`:
/// the model files into DIR (default: Findex's own Models folder), for shells that set Findex up on first launch
/// (the Mac app downloads them itself, with the same `FileFetcher`). A file already in the Hugging Face cache is
/// copied from there; anything else is downloaded, picking up where an earlier try stopped and automatically falling
/// back across configured mirrors when a source times out or fails. Every file is checked (size, SHA-256) before it
/// gets its name, so a file there is a good one.
///
/// JSON lines on stdout:
///   {"event":"file","name":…,"bytes":n,"from":"cache|download","source":…,"mirror":…}   a file started
///   {"event":"progress","name":…,"bytes":n,"total":n,"all_bytes":n,"all_total":n,"source":…}
///   {"event":"waiting"}                                                     no network yet: it waits for one
///   {"event":"verifying","name":…}                                          the SHA-256 check (about a second)
///   {"event":"retry","message":…,"seconds":n,"source":…,"switching":bool}   a failure it will try again after
///   {"event":"done","folder":…} | {"event":"error","message":…}             the end (exit 0 | 1)
func downloadModel(_ args: Arguments) throws -> Int32 {
    let folder = args.values["--to"].map(Arguments.folderURL) ?? ModelFiles.installed
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let missing = ModelFiles.missing(in: folder)
    if missing.isEmpty {
        emit(["event": "done", "folder": folder.path])
        return 0
    }
    let source = args.values["--source"].flatMap { ModelDownloadSource(rawValue: $0.lowercased()) }
        ?? ModelFiles.configuredSource()
    let customMirror = args.values["--mirror"] ?? ModelFiles.configuredCustomMirror()
    let candidates = ModelFiles.downloadCandidates(source: source, customMirror: customMirror)
    guard !candidates.isEmpty else {
        emit(["event": "error", "message": "Invalid custom mirror URL"])
        return 1
    }

    var done = ModelFiles.totalBytes - missing.reduce(0) { $0 + $1.bytes }
    var activeSourceIndex = 0

    for file in missing {
        let final = folder.appendingPathComponent(file.name)
        if let cached = ModelFiles.cachedCopy(of: file) {
            emit(["event": "verifying", "name": file.name])
            if (try? ModelFiles.sha256(of: cached)) == file.sha256 {
                emit(["event": "file", "name": file.name, "bytes": file.bytes, "from": "cache"])
                let partial = folder.appendingPathComponent(file.name + ".partial")
                try? FileManager.default.removeItem(at: partial)
                try FileManager.default.copyItem(at: cached, to: partial)
                try FileManager.default.moveItem(at: partial, to: final)
                done += file.bytes
                continue
            }
        }
        var failures = 0
        var roundFailures = 0
        let responseTimeout: TimeInterval = candidates.count > 1 ? 12 : 25
        while true {
            let endpoint = candidates[activeSourceIndex]
            guard let downloadURL = file.url(baseURL: endpoint.baseURL) else {
                emit(["event": "error", "message": "Invalid mirror URL: \(endpoint.baseURL)"])
                return 1
            }
            emit([
                "event": "file",
                "name": file.name,
                "bytes": file.bytes,
                "from": "download",
                "source": endpoint.id,
                "mirror": endpoint.baseURL,
            ])
            switch fetch(file, url: downloadURL, sourceID: endpoint.id, responseTimeout: responseTimeout, into: folder, before: done) {
            case .downloaded(let partial):
                emit(["event": "verifying", "name": file.name])
                guard try ModelFiles.sha256(of: partial) == file.sha256 else {
                    try? FileManager.default.removeItem(at: partial)
                    failures += 1
                    roundFailures += 1
                    if candidates.count > 1 {
                        activeSourceIndex = (activeSourceIndex + 1) % candidates.count
                    }
                    guard failures < 4 else {
                        emit(["event": "error", "message": "\(file.name) arrived damaged, please check the mirror or import locally"])
                        return 1
                    }
                    let nextEndpoint = candidates[activeSourceIndex]
                    emit([
                        "event": "retry",
                        "message": "\(file.name) arrived damaged",
                        "seconds": 0,
                        "source": nextEndpoint.id,
                        "switching": candidates.count > 1,
                    ])
                    continue
                }
                try FileManager.default.moveItem(at: partial, to: final)
                done += file.bytes
            case .failed(let message, let retry):
                failures += 1
                roundFailures += 1
                let canSwitch = candidates.count > 1
                if !retry && !(canSwitch && roundFailures < candidates.count) {
                    emit(["event": "error", "message": message])
                    return 1
                }
                guard failures <= max(20, candidates.count * 8) else {
                    emit(["event": "error", "message": message])
                    return 1
                }
                if canSwitch {
                    activeSourceIndex = (activeSourceIndex + 1) % candidates.count
                }
                let nextEndpoint = candidates[activeSourceIndex]
                // Switch to the next untried candidate immediately; back off only after a full round fails.
                let switchingNow = canSwitch && roundFailures < candidates.count
                let round = max(1, (failures - 1) / max(1, candidates.count) + 1)
                let seconds = switchingNow ? 0 : min(30, 1 << min(round, 5))
                if !switchingNow { roundFailures = 0 }
                emit([
                    "event": "retry",
                    "message": message,
                    "seconds": seconds,
                    "source": nextEndpoint.id,
                    "switching": canSwitch,
                ])
                if seconds > 0 {
                    Thread.sleep(forTimeInterval: Double(seconds))
                }
                continue
            }
            break
        }
    }
    emit(["event": "done", "folder": folder.path])
    return 0
}

/// `findex-engine import-model [--to DIR] <file>...`: verifies and imports manually downloaded model `.gguf` files into DIR.
func importModel(_ args: Arguments) throws -> Int32 {
    guard !args.positional.isEmpty else {
        emit(["event": "error", "message": "No model files were chosen"])
        return 1
    }
    let folder = args.values["--to"].map(Arguments.folderURL) ?? ModelFiles.installed
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)

    let urls = args.positional.map(Arguments.folderURL)
    var picked: [(file: ModelFiles.File, url: URL)] = []
    var problem = "Selected files do not match the required EmbeddingGemma 2 model files"
    for url in urls {
        guard FileManager.default.fileExists(atPath: url.path) else {
            problem = "File not found: \(url.lastPathComponent)"
            continue
        }
        let size = FileFetcher.size(of: url)
        guard let file = ModelFiles.all.first(where: { $0.bytes == size }) else {
            if let named = ModelFiles.all.first(where: { $0.name == url.lastPathComponent }) {
                problem = "\(named.name) size mismatch (\(size) bytes, expected \(named.bytes) bytes)"
            }
            continue
        }
        if !picked.contains(where: { $0.file == file }) {
            picked.append((file, url))
        }
    }
    guard !picked.isEmpty else {
        emit(["event": "error", "message": problem])
        return 1
    }

    var imported: [String] = []
    for (file, sourceURL) in picked {
        let final = folder.appendingPathComponent(file.name)
        let partial = folder.appendingPathComponent(file.name + ".partial")
        if sourceURL.standardizedFileURL == final.standardizedFileURL {
            guard (try? ModelFiles.sha256(of: final)) == file.sha256 else {
                emit(["event": "error", "message": "\(file.name) failed SHA-256 verification"])
                return 1
            }
            imported.append(file.name)
            continue
        }
        try? FileManager.default.removeItem(at: partial)
        try FileManager.default.copyItem(at: sourceURL, to: partial)
        guard (try? ModelFiles.sha256(of: partial)) == file.sha256 else {
            try? FileManager.default.removeItem(at: partial)
            emit(["event": "error", "message": "\(file.name) failed SHA-256 verification"])
            return 1
        }
        try? FileManager.default.removeItem(at: final)
        try FileManager.default.moveItem(at: partial, to: final)
        imported.append(file.name)
    }

    let missing = ModelFiles.missing(in: folder).map(\.name)
    emit([
        "event": "imported",
        "imported": imported,
        "missing": missing,
        "ready": missing.isEmpty,
        "folder": folder.path,
    ])
    return 0
}

/// One try at one file: blocks until `FileFetcher` is through with it.
private func fetch(
    _ file: ModelFiles.File,
    url: URL,
    sourceID: String,
    responseTimeout: TimeInterval,
    into folder: URL,
    before done: Int64
) -> FileFetcher.Outcome {
    let finished = DispatchSemaphore(value: 0)
    let result = OutcomeBox()
    let fetcher = FileFetcher(file: file, folder: folder, url: url, responseTimeout: responseTimeout, progress: { written in
        emit(["event": "progress", "name": file.name, "bytes": written, "total": file.bytes,
              "all_bytes": done + written, "all_total": ModelFiles.totalBytes, "source": sourceID])
    }, waiting: {
        emit(["event": "waiting"])
    }, done: { outcome in
        result.outcome = outcome
        finished.signal()
    })
    fetcher.start()
    finished.wait()
    return result.outcome ?? .failed("the download stopped", retry: true)
}

private final class OutcomeBox: @unchecked Sendable {   // written once, before the semaphore is signalled
    var outcome: FileFetcher.Outcome?
}
