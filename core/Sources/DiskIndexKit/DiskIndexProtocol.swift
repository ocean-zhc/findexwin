import Foundation

/// The JSON-lines API exposed by `findex-index stdio`. Filters are separate fields so paths and
/// patterns do not need query-language or shell escaping.
public struct DiskIndexRequest: Encodable, Sendable {
    public var op: String
    public var q: String?
    public var pattern: String?
    public var mode: String?
    public var scope: String?
    public var ext: String?
    public var type: String?
    public var kind: String?
    public var size: String?
    public var mtime: String?
    public var caseMode: String?
    public var near: String?
    public var file: String?
    public var cwd: String?
    public var path: String?
    public var patterns: [String]?
    public var paths: [String]?
    public var glob: [String]?
    public var git: Bool?
    public var ignored: Bool?
    public var boost: Bool?
    public var defs: Bool?
    public var limit: Int?
    public var offset: Int?
    public var cursor: Int?
    public var context: Int?
    public var perFile: Int?
    public var budgetMS: Int?
    var id: String?

    public init(op: String = "search", q: String? = nil) {
        self.op = op
        self.q = q
    }

    enum CodingKeys: String, CodingKey {
        case op, q, pattern, mode, ext, type, kind, size, mtime, near, file, cwd, path
        case patterns, paths, glob, git, ignored, boost, defs, limit, offset, cursor, context, id
        case scope = "in", caseMode = "case", perFile = "per_file", budgetMS = "budget_ms"
    }

    func encoded(id: String) throws -> Data {
        for (key, value) in [("limit", limit), ("per_file", perFile)] {
            if let value, value < 1 { throw DiskIndexError.invalidRequest("\(key) must be positive.") }
        }
        for (key, value) in [("offset", offset), ("cursor", cursor), ("context", context), ("budget_ms", budgetMS)] {
            if let value, value < 0 { throw DiskIndexError.invalidRequest("\(key) cannot be negative.") }
        }
        var request = self
        request.id = id
        var data = try JSONEncoder().encode(request)
        guard data.count <= 65_536 else { throw DiskIndexError.invalidRequest("The search request is too large.") }
        data.append(0x0A)
        return data
    }
}

public struct DiskIndexHit: Decodable, Sendable {
    public let path: String
    public let kind: String
    public let size: UInt64
    public let mtime: UInt32
    public let score: Int
    public let git: String?
}

public struct DiskIndexMatch: Decodable, Sendable {
    public let line: Int
    public let text: String
    /// DiskIndex returns UTF-8 byte offsets, not Swift character indices.
    public let col: Int
    public let ranges: [[Int]]
    public let isDefinition: Bool?
    public let before: [String]?
    public let after: [String]?

    enum CodingKeys: String, CodingKey {
        case line, text, col, ranges, before, after
        case isDefinition = "def"
    }
}

public struct DiskIndexFileMatches: Decodable, Sendable {
    public let path: String
    public let git: String?
    public let matches: [DiskIndexMatch]
}

/// `grep` reports a file count while the `git` operation reports whether its snapshot is ready.
public enum DiskIndexRead: Decodable, Sendable {
    case files(Int)
    case gitReady(Bool)

    public init(from decoder: any Decoder) throws {
        let value = try decoder.singleValueContainer()
        if let count = try? value.decode(Int.self) { self = .files(count) }
        else { self = .gitReady(try value.decode(Bool.self)) }
    }
}

public struct DiskIndexResponse: Decodable, Sendable {
    public let ok: Bool
    public let id: String?
    public let error: String?
    public let hits: [DiskIndexHit]?
    public let files: [DiskIndexFileMatches]?
    public let next: Int?
    public let tookUS: UInt64?
    public let source: String?
    public let complete: Bool?
    public let indexing: Int?
    public let candidates: Int?
    public let read: DiskIndexRead?
    public let root: String?
    public let changed: Int?
    public let entries: Int?
    public let dirs: Int?
    public let overlay: Int?
    public let removed: Int?
    public let eventID: UInt64?
    public let indexBytes: Int?
    public let contentDocs: Int?
    public let contentSegments: Int?
    public let contentBytes: Int?
    public let contentPending: Int?
    public let fullDiskAccess: Bool?
    public let owner: Bool?
    public let scheduled: Bool?
    public let scores: [Double]?

    enum CodingKeys: String, CodingKey {
        case ok, id, error, hits, files, next, source, complete, indexing, candidates, read, root, changed
        case entries, dirs, overlay, removed, owner, scheduled, scores
        case tookUS = "took_us", eventID = "event_id", indexBytes = "index_bytes"
        case contentDocs = "content_docs", contentSegments = "content_segments"
        case contentBytes = "content_bytes", contentPending = "content_pending"
        case fullDiskAccess = "full_disk_access"
    }
}

public enum DiskIndexError: Error, LocalizedError, Sendable {
    case unavailable
    case invalidRequest(String)
    case launch(String)
    case backend(String)
    case connectionClosed
    case invalidResponse
    case timeout

    public var errorDescription: String? {
        switch self {
        case .unavailable:
            "DiskIndex is unavailable. Build the bundled helper with scripts/build-indexer.sh, or install findex-index in ~/.local/bin."
        case .invalidRequest(let message), .backend(let message): message
        case .launch(let message): "Could not start DiskIndex: \(message)"
        case .connectionClosed: "The DiskIndex connection closed. Search again to reconnect."
        case .invalidResponse: "DiskIndex returned an invalid response. Search again to reconnect."
        case .timeout: "DiskIndex took too long to respond. Search again to reconnect."
        }
    }
}
