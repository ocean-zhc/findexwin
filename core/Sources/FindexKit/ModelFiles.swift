#if canImport(CryptoKit)
import CryptoKit
#endif
import Foundation

/// Where to fetch the model files from.
public enum ModelDownloadSource: String, Sendable, Equatable, CaseIterable {
    /// Automatic selection with fallback: prefers China mirror on CN/zh-Hans environments, Hugging Face elsewhere.
    case auto = "auto"
    /// Domestic Hugging Face mirror (hf-mirror.com).
    case hfMirror = "hf-mirror"
    /// Official Hugging Face Hub (huggingface.co).
    case huggingFace = "huggingface"
    /// User-supplied mirror base URL or directory URL.
    case custom = "custom"
}

/// A concrete mirror endpoint tried during a model download.
public struct ModelDownloadEndpoint: Sendable, Equatable {
    public let id: String
    public let baseURL: String

    public init(id: String, baseURL: String) {
        self.id = id
        self.baseURL = baseURL
    }
}

/// The EmbeddingGemma 2 files the app runs: ggml-org's Q8_0 GGUF conversion at one pinned revision of the repo (made
/// from google/embeddinggemma-2 at 914f7f8, the weights the mlx-vlm reference runs). Never the F16 files: the model's
/// activations overflow float16.
///
/// The app downloads them on first launch (`ModelDownload`) and the helper loads them (`LlamaModels`); this is what
/// both agree on.
public enum ModelFiles {
    public static let repository = "ggml-org/embeddinggemma-2-GGUF"
    public static let revision = "bfcd298762cc34d0357ece5ebdd31791a3a374d8"
    public static let huggingFaceBaseURL = "https://huggingface.co"
    public static let hfMirrorBaseURL = "https://hf-mirror.com"

    public struct File: Sendable, Equatable {
        public let name: String
        public let bytes: Int64
        public let sha256: String

        /// Hugging Face's address for this file at the pinned revision (it redirects to a CDN that takes HTTP ranges).
        public var url: URL {
            ModelFiles.url(for: self, baseURL: ModelFiles.huggingFaceBaseURL)!
        }

        /// Address for this file on a given mirror or custom directory base URL.
        public func url(baseURL: String) -> URL? {
            ModelFiles.url(for: self, baseURL: baseURL)
        }
    }

    /// Builds a download URL for `file` from a Hugging Face mirror origin (`https://hf-mirror.com`),
    /// a direct directory prefix (`https://cdn.example.com/findex/models`), or a template containing `{file}`.
    public static func url(for file: File, baseURL rawBase: String) -> URL? {
        let trimmed = rawBase.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        if trimmed.contains("{file}") {
            let expanded = trimmed.replacingOccurrences(of: "{file}", with: file.name)
            guard let parsed = URL(string: expanded),
                  let scheme = parsed.scheme?.lowercased(),
                  scheme == "http" || scheme == "https",
                  parsed.host != nil else { return nil }
            return parsed
        }
        guard let parsed = URL(string: trimmed),
              let scheme = parsed.scheme?.lowercased(),
              scheme == "http" || scheme == "https",
              parsed.host != nil else { return nil }
        let clean = trimmed.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        if parsed.path.isEmpty || parsed.path == "/" {
            return URL(string: "\(clean)/\(repository)/resolve/\(revision)/\(file.name)")
        }
        if parsed.path.hasSuffix("/\(file.name)") {
            return parsed
        }
        return URL(string: "\(clean)/\(file.name)")
    }

    /// Whether automatic mode should try the domestic China mirror before huggingface.co.
    public static func shouldPreferChinaMirror(
        environment: [String: String] = ProcessInfo.processInfo.environment,
        locale: Locale = .current,
        timeZone: TimeZone = .current
    ) -> Bool {
        if let override = environment["FINDEX_PREFER_CN_MIRROR"]?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(),
           !override.isEmpty {
            if ["1", "true", "yes", "on"].contains(override) { return true }
            if ["0", "false", "no", "off"].contains(override) { return false }
        }
        if let lang = environment["FINDEX_LANG"]?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(),
           lang.hasPrefix("zh") {
            return true
        }
        let region: String
        #if os(macOS) || os(iOS) || os(tvOS) || os(watchOS)
        region = locale.region?.identifier.uppercased() ?? ""
        #else
        region = locale.regionCode?.uppercased() ?? ""
        #endif
        if region == "CN" { return true }
        let id = locale.identifier.lowercased()
        if id.contains("_cn") || id.contains("-cn") || id.contains("hans") { return true }
        let tz = timeZone.identifier
        if tz == "Asia/Shanghai" || tz == "Asia/Chongqing" || tz == "Asia/Harbin" || tz == "Asia/Urumqi" {
            return true
        }
        return false
    }

    /// Reads the configured source mode from `FINDEX_MODEL_SOURCE` (default `.auto`).
    public static func configuredSource(environment: [String: String] = ProcessInfo.processInfo.environment) -> ModelDownloadSource {
        guard let raw = environment["FINDEX_MODEL_SOURCE"]?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(),
              let parsed = ModelDownloadSource(rawValue: raw) else {
            return .auto
        }
        return parsed
    }

    /// Reads the configured custom mirror URL from `FINDEX_MODEL_MIRROR`.
    public static func configuredCustomMirror(environment: [String: String] = ProcessInfo.processInfo.environment) -> String? {
        guard let raw = environment["FINDEX_MODEL_MIRROR"]?.trimmingCharacters(in: .whitespacesAndNewlines),
              !raw.isEmpty else { return nil }
        return raw
    }

    /// Ordered candidate endpoints to try for `source`. Deduplicated by normalized base URL.
    public static func downloadCandidates(
        source: ModelDownloadSource = .auto,
        customMirror: String? = nil,
        preferChinaMirror: Bool? = nil,
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) -> [ModelDownloadEndpoint] {
        var result: [ModelDownloadEndpoint] = []
        var seen = Set<String>()
        func append(_ id: String, _ rawBase: String?) {
            guard let rawBase else { return }
            let clean = rawBase.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "/"))
            guard !clean.isEmpty, url(for: text, baseURL: clean) != nil else { return }
            let key = clean.lowercased()
            if seen.insert(key).inserted {
                result.append(ModelDownloadEndpoint(id: id, baseURL: clean))
            }
        }

        switch source {
        case .hfMirror:
            append("hf-mirror", hfMirrorBaseURL)
        case .huggingFace:
            append("huggingface", huggingFaceBaseURL)
        case .custom:
            append("custom", customMirror)
        case .auto:
            append("hf-endpoint", environment["HF_ENDPOINT"])
            let preferCN = preferChinaMirror ?? shouldPreferChinaMirror(environment: environment)
            if preferCN {
                append("hf-mirror", hfMirrorBaseURL)
                append("huggingface", huggingFaceBaseURL)
            } else {
                append("huggingface", huggingFaceBaseURL)
                append("hf-mirror", hfMirrorBaseURL)
            }
        }
        return result
    }

    /// The download links for the preferred endpoint of `source`, one per line.
    public static func links(
        source: ModelDownloadSource = .auto,
        customMirror: String? = nil,
        preferChinaMirror: Bool? = nil,
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) -> String {
        let base = downloadCandidates(
            source: source,
            customMirror: customMirror,
            preferChinaMirror: preferChinaMirror,
            environment: environment
        ).first?.baseURL ?? huggingFaceBaseURL
        return all.compactMap { $0.url(baseURL: base)?.absoluteString }.joined(separator: "\n")
    }

    /// The text model (310 MB): all that queries need.
    public static let text = File(name: "embeddinggemma-2-Q8_0.gguf", bytes: 309_855_456,
                                  sha256: "2188ac1deca4b77dffefd603c2776a9d76d9d74ec01841392982ebb840b09135")
    /// The image and audio encoders (555 MB).
    public static let media = File(name: "mmproj-embeddinggemma-2-Q8_0.gguf", bytes: 554_821_024,
                                   sha256: "c4a8a52691ecef40618438928bdf9e68379b854e24166f292592353db0aab64f")
    /// In download order.
    public static let all = [text, media]
    public static let totalBytes = all.reduce(0) { $0 + $1.bytes }

    /// Where the app keeps them (`AppPaths`).
    public static let installed = AppPaths.applicationSupport.appendingPathComponent("Models")

    /// The pinned revision's folder in the Hugging Face cache (`hf download` puts the files there): `$HF_HUB_CACHE`,
    /// `$HF_HOME/hub`, or `~/.cache/huggingface/hub`.
    public static var huggingFaceSnapshot: URL {
        let environment = ProcessInfo.processInfo.environment
        let hub = environment["HF_HUB_CACHE"].map { URL(fileURLWithPath: $0) }
            ?? environment["HF_HOME"].map { URL(fileURLWithPath: $0).appendingPathComponent("hub") }
            ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".cache/huggingface/hub")
        return hub.appendingPathComponent("models--\(repository.replacingOccurrences(of: "/", with: "--"))/snapshots/\(revision)")
    }

    /// `file` in the Hugging Face cache, when it's there at the right size (its checksum is for the caller to check).
    public static func cachedCopy(of file: File) -> URL? {
        let url = huggingFaceSnapshot.appendingPathComponent(file.name).resolvingSymlinksInPath()
        let size = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? NSNumber)?.int64Value
        return size == file.bytes ? url : nil
    }

    /// The files that aren't in `folder` yet. Only verified files get their final name, so being there is enough.
    public static func missing(in folder: URL) -> [File] {
        all.filter { !FileManager.default.fileExists(atPath: folder.appendingPathComponent($0.name).path) }
    }

    /// The SHA-256 of a file as lowercase hex, read in 8 MB pieces (a 555 MB file takes about half a second).
    public static func sha256(of url: URL) throws -> String {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        var hasher = SHA256()
        while true {
            let done = try autoreleasepool { () -> Bool in
                guard let data = try handle.read(upToCount: 8 << 20), !data.isEmpty else { return true }
                hasher.update(data: data)
                return false
            }
            if done { break }
        }
        return hasher.finalize().map { String(format: "%02x", $0) }.joined()
    }
}
