import AppKit
import Observation

/// State the menubar, the panel and the windows share. Engine updates arrive on the main thread.
@Observable
final class AppModel {
    var status = EngineStatus()
    var settings: AppSettings
    var hotkey: KeyCombo?
    let download: ModelDownload
    /// A newer Findex the daily check found ("0.6.1"), until you open it (`Updates`).
    var updateAvailable: String?

    init(settings: AppSettings, download: ModelDownload) {
        self.settings = settings
        self.download = download
    }

    var hasFolders: Bool { !settings.roots.isEmpty }
    /// Code search is on (there are code folders).
    var hasCode: Bool { !settings.codeRoots.isEmpty }

    /// One line for the menu and the windows: what the index is doing.
    var statusLine: String {
        let status = self.status
        guard hasFolders else { return L("No folders chosen yet") }
        switch status.activity {
        case .starting: return L("Starting…")
        case .failed(let problem): return "⚠︎ \(LT(problem))"
        case .syncing: return L("Checking folders…")
        case .indexing(let done, let total):
            let percent = total > 0 ? Int((Double(done) / Double(total) * 100).rounded(.down)) : 0
            return L("Indexing \(percent)% · \(done.formatted()) of \(total.formatted())")
        case .finishing(let done, let total, let files):
            let percent = total > 0 ? Int((Double(done) / Double(total) * 100).rounded(.down)) : 0
            if files == 1 { return L("Reading the rest of 1 long file · \(percent)%") }
            if files > 0 { return L("Reading the rest of \(files.formatted()) long files · \(percent)%") }
            return L("Reading the rest of long files · \(percent)%")
        case .idle:
            if let line = downloadLine { return line }
            if let code = status.code.indexing, code.total > 0 {
                let percent = Int((Double(code.done) / Double(code.total) * 100).rounded(.down))
                return L("Indexing code \(percent)% · \(code.done.formatted()) of \(code.total.formatted())")
            }
            let waiting = status.pending == 1 ? L("1 file waiting") : L("\(status.pending.formatted()) files waiting")
            let indexed = status.searchable == 1 ? L("1 file indexed") : L("\(status.searchable.formatted()) files indexed")
            if status.pending > 0, status.paused { return L("Paused · \(waiting)") }
            if let until = status.heldUntil, !status.paused {
                let time = until.formatted(.dateTime.hour().minute().locale(Localization.shared.locale))
                return L("\(status.pending > 0 ? waiting : indexed) · indexing from \(time)")
            }
            if status.pending > 0, let reason = status.waitingFor { return "\(waiting) · \(LT(reason))" }
            if status.pending > 0 {
                return status.pending == 1 ? L("1 file waiting to be indexed") : L("\(status.pending.formatted()) files waiting to be indexed")
            }
            if status.unfinished > 0 {
                let rest = status.unfinished == 1 ? L("1 long file to finish") : L("\(status.unfinished.formatted()) long files to finish")
                if status.paused { return L("Paused · \(rest)") }
                if let reason = status.waitingFor { return "\(rest) · \(LT(reason))" }
            }
            return status.paused ? L("\(indexed) · paused") : indexed
        }
    }

    private var downloadLine: String? {
        switch download.phase {
        case .ready: nil
        case .downloading: L("Downloading the model · \(Int(download.fraction * 100))%")
        case .verifying: L("Checking the model download…")
        case .retrying: L("Model download: waiting for the network")
        case .failed: L("⚠︎ The model download stopped")
        case .needed: status.pending > 0 ? L("The model isn't downloaded yet") : nil
        }
    }

    /// 0…1 for the menubar ring and progress bars: the model download, then an indexing pass or the rest of long files.
    var progress: Double? {
        if download.isActive { return download.fraction }
        switch status.activity {
        case .indexing(let done, let total) where total > 0: return Double(done) / Double(total)
        case .finishing(let done, let total, _) where total > 0: return Double(done) / Double(total)
        case .idle:
            guard let code = status.code.indexing, code.total > 0 else { return nil }
            return Double(code.done) / Double(code.total)
        default: return nil
        }
    }

    /// One line about the code index, for Settings → Code: "812 code files indexed", "Indexing code 42%…".
    var codeStatusLine: String {
        let code = status.code
        guard hasCode else { return L("Code search is off") }
        if !download.isReady { return L("Code is read once the model has downloaded") }
        if let indexing = code.indexing, indexing.total > 0 {
            let percent = Int((Double(indexing.done) / Double(indexing.total) * 100).rounded(.down))
            return L("Indexing code \(percent)% · \(indexing.done.formatted()) of \(indexing.total.formatted())")
        }
        if code.pending > 0, status.paused { return L("Paused · \(code.pending.formatted()) code files waiting") }
        if code.pending > 0, let reason = status.waitingFor {
            return L("\(code.pending.formatted()) code files waiting · \(LT(reason))")
        }
        if code.pending > 0, let until = status.heldUntil {
            let time = until.formatted(.dateTime.hour().minute().locale(Localization.shared.locale))
            return L("\(code.pending.formatted()) code files waiting · indexing from \(time)")
        }
        if code.pending > 0, status.pending > 0 {
            return L("\(code.pending.formatted()) code files waiting · read after your other files")
        }
        let indexed = code.searchable == 1 ? L("1 code file indexed") : L("\(code.searchable.formatted()) code files indexed")
        return code.pending > 0 ? L("\(indexed) · \(code.pending.formatted()) waiting") : indexed
    }

    /// A few words for the search bar while results may be incomplete: "Indexing 42%", "Downloading model · 42%".
    var activityBadge: String? {
        if download.isActive { return L("Downloading model · \(Int(download.fraction * 100))%") }
        if case .indexing(let done, let total) = status.activity, total > 0 {
            return L("Indexing \(Int(Double(done) / Double(total) * 100))%")
        }
        if status.paused, status.pending > 0 { return L("Indexing paused") }
        return nil
    }

    /// Why meaning search can't run yet (words still match), or nil.
    var meaningUnavailable: String? {
        guard !download.isReady else { return nil }
        if download.isActive {
            return L("Matching words only until the model has downloaded (\(Int(download.fraction * 100))%)")
        }
        return L("Matching words only: the model isn't downloaded")
    }

    /// Why results may be incomplete right now, or nil.
    var resultsCaveat: String? {
        if let meaningUnavailable { return meaningUnavailable }
        if case .indexing(let done, let total) = status.activity, total > 0 {
            return L("Still indexing (\(Int(Double(done) / Double(total) * 100))%): some files aren't in yet")
        }
        if status.pending > 0 {
            return status.pending == 1 ? L("1 file isn't indexed yet") : L("\(status.pending.formatted()) files aren't indexed yet")
        }
        return nil
    }
}
