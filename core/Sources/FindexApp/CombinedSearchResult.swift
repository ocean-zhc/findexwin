import Foundation
import UniformTypeIdentifiers

enum SearchMatchSource: String, CaseIterable, Identifiable {
    case meaning, name, content, symbol, recent
    var id: Self { self }
    var title: String {
        switch self {
        case .meaning: L("Meaning")
        case .name: L("Name")
        case .content: L("Content")
        case .symbol: L("Symbol")
        case .recent: L("Recent")
        }
    }
    var symbol: String {
        switch self {
        case .meaning: "sparkles"
        case .name: "doc"
        case .content: "text.alignleft"
        case .symbol: "function"
        case .recent: "clock"
        }
    }
}

enum CombinedResultKind: String, CaseIterable, Identifiable {
    case screenshots, images, documents, video, audio, code, folders, other
    var id: Self { self }
    var title: String {
        switch self {
        case .screenshots: L("Screenshots")
        case .images: L("Images")
        case .documents: L("Documents")
        case .video: L("Video")
        case .audio: L("Audio")
        case .code: L("Code")
        case .folders: L("Folders")
        case .other: L("Other")
        }
    }
    var symbol: String {
        switch self {
        case .screenshots: "camera.viewfinder"
        case .images: "photo"
        case .documents: "doc.text"
        case .video: "film"
        case .audio: "waveform"
        case .code: "chevron.left.forwardslash.chevron.right"
        case .folders: "folder"
        case .other: "doc"
        }
    }
}

/// One file, with all observed match reasons and both engines' navigation information intact.
struct CombinedSearchResult: Identifiable {
    let id: String
    private(set) var semantic: ResultRow?
    private(set) var file: DiskIndexRow?
    private(set) var sources: Set<SearchMatchSource> = []
    private var rank: Double = 0

    var url: URL { URL(fileURLWithPath: id) }
    var name: String { url.lastPathComponent }
    var title: String { "\u{200E}" + name }
    var folder: String { (url.deletingLastPathComponent().path as NSString).abbreviatingWithTildeInPath }
    var excerpt: String? { semantic?.excerpt ?? file?.matches.first?.text }

    /// Visual files still need their picture when text matches are also available (for example OCR).
    var needsFilePreview: Bool {
        guard semantic == nil, let file else { return false }
        return file.matches.isEmpty || [.screenshots, .images, .video, .audio].contains(kind)
            || url.pathExtension.lowercased() == "pdf"
    }

    var kind: CombinedResultKind {
        if let semantic {
            switch semantic.kind {
            case .screenshot: return .screenshots
            case .image: return .images
            case .pdf, .doc: return .documents
            case .video: return .video
            case .audio: return .audio
            case .code: return .code
            }
        }
        if file?.kind == "dir" { return .folders }
        let ext = url.pathExtension.lowercased()
        if Self.extensions["code"]!.contains(ext)
            || ["makefile", "dockerfile", "gemfile", "rakefile", "justfile"].contains(name.lowercased()) { return .code }
        let type = UTType(filenameExtension: ext)
        if Self.extensions["image"]!.contains(ext) || type?.conforms(to: .image) == true {
            let lower = name.lowercased()
            // Indexed screenshot metadata takes precedence; names are the fallback for unindexed pictures.
            let screenshot = ["screenshot", "screen shot", "cleanshot", "scr-", "截屏", "截图", "螢幕截圖"]
                .contains { lower.hasPrefix($0) }
                || url.deletingLastPathComponent().lastPathComponent.lowercased() == "screenshots"
            return screenshot ? .screenshots : .images
        }
        if Self.extensions["video"]!.contains(ext) || type?.conforms(to: .movie) == true { return .video }
        if Self.extensions["audio"]!.contains(ext) || type?.conforms(to: .audio) == true { return .audio }
        if Self.extensions["doc"]!.contains(ext) || type?.conforms(to: .text) == true
            || type?.conforms(to: .pdf) == true { return .documents }
        return .other
    }

    static func merge(semantic: [ResultRow], files: [DiskIndexRow]) -> [CombinedSearchResult] {
        var combined: [String: CombinedSearchResult] = [:]
        for (index, row) in semantic.enumerated() {
            let path = row.url.standardizedFileURL.path
            var result = combined[path] ?? CombinedSearchResult(id: path)
            if result.semantic == nil {
                result.semantic = row
                result.rank += 1 / (60 + Double(index + 1))
            }
            if row.matchedMeaning { result.sources.insert(.meaning) }
            // A semantic hit's display segment can differ from its keyword segment, so do not infer the latter.
            if !row.matchedMeaning {
                if row.segment == .name { result.sources.insert(.name) }
                else if row.matchedWords { result.sources.insert(.content) }
            }
            combined[path] = result
        }
        for (index, row) in files.enumerated() {
            let path = row.url.standardizedFileURL.path
            var result = combined[path] ?? CombinedSearchResult(id: path)
            if result.file == nil {
                result.file = row
                result.rank += 1 / (60 + Double(index + 1))
            } else if let previous = result.file {
                var seen = Set(previous.matches.map { "\($0.line)\u{0}\($0.text)" })
                let matches = previous.matches + row.matches.filter { seen.insert("\($0.line)\u{0}\($0.text)").inserted }
                result.file = DiskIndexRow(path: previous.path, kind: previous.kind,
                                         size: previous.size ?? row.size, modified: previous.modified ?? row.modified,
                                         git: previous.git ?? row.git, matches: matches,
                                         sources: previous.sources.union(row.sources))
            }
            result.sources.formUnion(row.sources.compactMap { SearchMatchSource(rawValue: $0.rawValue) })
            combined[path] = result
        }
        // Rank fusion compares positions, not incompatible cosine and fuzzy-name scores.
        return combined.values.sorted {
            if $0.rank != $1.rank { return $0.rank > $1.rank }
            return $0.id < $1.id
        }
    }

    /// DiskIndex has already checked its hits. Apply the same metadata constraints to semantic-only matches.
    func accepts(filters: DiskIndexFilters, now: Date = Date()) -> Bool {
        if file != nil { return true }
        let scope = filters.scope.trimmingCharacters(in: .whitespacesAndNewlines)
        if !scope.isEmpty {
            let root = URL(fileURLWithPath: (scope as NSString).expandingTildeInPath).standardizedFileURL
            if root.path != "/", !id.hasPrefix(root.path + "/") {
                let resolved = root.resolvingSymlinksInPath().path
                if resolved != "/", !id.hasPrefix(resolved + "/") { return false }
            }
        }
        guard let semantic else { return false }
        // A semantic-only hit has no live Git status; do not let it bypass a Git filter.
        if !filters.git.isEmpty || filters.hideIgnored { return false }
        if !filters.kind.isEmpty && !["file", "f"].contains(filters.kind) { return false }
        var allowed = Set(filters.ext.trimmingCharacters(in: .whitespacesAndNewlines).lowercased().split(separator: ",").map {
            String($0.drop(while: { $0 == "." }))
        })
        for type in filters.type.split(separator: ",") {
            guard let extensions = Self.extensions[String(type)] else { return false }
            allowed.formUnion(extensions)
        }
        if !allowed.isEmpty && !allowed.contains(url.pathExtension.lowercased()) { return false }
        if !Self.inRange(Double(max(0, semantic.size)), expression: filters.size, units: Self.sizeUnits) { return false }
        let age = now.timeIntervalSince1970.rounded(.down) - semantic.modified.timeIntervalSince1970.rounded(.down)
        if !filters.mtime.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && age < 0 { return false }
        return Self.inRange(age, expression: filters.mtime, units: Self.ageUnits)
    }

    // These units and inclusive bounds match indexer/src/query.rs (including > and < being inclusive).
    private static let sizeUnits: [String: Double] = ["": 1, "b": 1, "k": 1e3, "kb": 1e3, "m": 1e6,
                                                     "mb": 1e6, "g": 1e9, "gb": 1e9, "t": 1e12, "tb": 1e12]
    private static let ageUnits: [String: Double] = ["s": 1, "m": 60, "min": 60, "h": 3600, "": 86400,
                                                    "d": 86400, "w": 604800, "mo": 2592000, "y": 31536000]

    private static func inRange(_ value: Double, expression: String, units: [String: Double]) -> Bool {
        let text = expression.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !text.isEmpty else { return true }
        func number(_ text: String) -> Double? {
            let digits = text.prefix { $0.isASCII && ($0.isNumber || $0 == ".") }
            guard let n = Double(digits), n.isFinite, n >= 0,
                  let unit = units[String(text.dropFirst(digits.count))] else { return nil }
            return (n * unit).rounded(.down)
        }
        for prefix in [">=", "<=", ">", "<"] where text.hasPrefix(prefix) {
            guard let boundary = number(String(text.dropFirst(prefix.count))) else { return false }
            return prefix.hasPrefix(">") ? value >= boundary : value <= boundary
        }
        let ends = text.components(separatedBy: "..")
        if ends.count == 2, let lower = number(ends[0]), let upper = number(ends[1]) {
            return value >= lower && value <= upper
        }
        return number(text).map { value == $0 } ?? false
    }

    // Extension groups are shared with DiskIndex's type: filter, which unions type: with ext:.
    private static let extensions: [String: Set<String>] = [
        "image": Set("png jpg jpeg gif heic heif webp tiff tif bmp svg raw cr2 cr3 nef arw dng psd ico icns avif jxl".split(separator: " ").map(String.init)),
        "video": Set("mp4 mov m4v mkv avi webm wmv flv mpg mpeg 3gp hevc".split(separator: " ").map(String.init)),
        "audio": Set("mp3 m4a aac wav flac aiff aif ogg opus alac caf mid midi m4r".split(separator: " ").map(String.init)),
        "doc": Set("pdf doc docx pages txt md rtf odt key ppt pptx numbers xls xlsx csv epub tex".split(separator: " ").map(String.init)),
        "code": Set("rs c h cc cpp hpp m mm swift go py js mjs cjs ts tsx jsx java kt rb php cs sh zsh bash fish lua sql html css scss json yaml yml toml xml vue svelte zig nim hs ml ex exs erl clj dart r jl metal glsl wgsl proto graphql nix".split(separator: " ").map(String.init)),
        "archive": Set("zip tar gz tgz bz2 xz 7z rar dmg pkg iso zst lz4 xip".split(separator: " ").map(String.init)),
        "font": Set("ttf otf woff woff2 ttc dfont".split(separator: " ").map(String.init)),
    ]
}
