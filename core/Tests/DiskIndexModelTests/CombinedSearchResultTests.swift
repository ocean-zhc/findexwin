import Foundation
import Testing
@testable import FindexKit
@testable import DiskIndexKit
@testable import DiskIndexModelSupport

@MainActor @Test func combinedFileKeepsAllSourcesAndBothNavigationTargets() throws {
    let semantic = semanticRow("/tmp/lease.pdf", kind: .pdf, segment: .page, z: 3, keyword: 1, location: 7)
    let match = try contentMatch(line: 42, text: "lease agreement")
    let name = fileRow("/tmp/folder/../lease.pdf", sources: [.name])
    let content = fileRow("/tmp/lease.pdf", sources: [.content], matches: [match])
    let results = CombinedSearchResult.merge(semantic: [semantic], files: [name, content])
    #expect(results.count == 1)
    let result = try #require(results.first)
    #expect(result.sources == [.meaning, .name, .content])
    #expect(result.semantic?.loc == 7)
    #expect(result.file?.matches.first?.line == 42)
    #expect(result.kind == .documents)
}

@MainActor @Test func sourceBadgesOnlyClaimObservedEvidence() throws {
    let meaning = semanticRow("/tmp/meaning.pdf", kind: .pdf, segment: .page, z: 3, keyword: 1)
    let name = semanticRow("/tmp/name.pdf", kind: .pdf, segment: .name, keyword: 1)
    let content = semanticRow("/tmp/content.pdf", kind: .pdf, segment: .page, keyword: 1)
    let rows = CombinedSearchResult.merge(semantic: [meaning, name, content], files: [])
    #expect(rows.first { $0.id == meaning.id }?.sources == [.meaning])
    #expect(rows.first { $0.id == name.id }?.sources == [.name])
    #expect(rows.first { $0.id == content.id }?.sources == [.content])
}

@MainActor @Test func fusionIsDeterministicAndDoesNotFoldPathCase() throws {
    let both = semanticRow("/tmp/both.pdf", kind: .pdf, segment: .page, z: 3)
    let files = [fileRow("/tmp/A.swift", sources: [.name]), fileRow("/tmp/a.swift", sources: [.content]),
                 fileRow(both.id, sources: [.name])]
    let result = CombinedSearchResult.merge(semantic: [both], files: files)
    #expect(result.count == 3)
    #expect(result.first?.id == both.id)
    #expect(result.map(\.id) == CombinedSearchResult.merge(semantic: [both], files: files).map(\.id))
}

@MainActor @Test func fileKindsWorkBeforeSemanticIndexing() throws {
    let files = [fileRow("/tmp/IMG.JPG", sources: [.name]), fileRow("/tmp/截图 2026.png", sources: [.name]),
                 fileRow("/tmp/main.swift", sources: [.content]), fileRow("/tmp/notes.md", sources: [.name]),
                 fileRow("/tmp/folder", sources: [.name], kind: "dir")]
    let rows = CombinedSearchResult.merge(semantic: [], files: files)
    let kinds = Dictionary(uniqueKeysWithValues: rows.map { ($0.name, $0.kind) })
    #expect(kinds["IMG.JPG"] == .images)
    #expect(kinds["截图 2026.png"] == .screenshots)
    #expect(kinds["main.swift"] == .code)
    #expect(kinds["notes.md"] == .documents)
    #expect(kinds["folder"] == .folders)
}

@MainActor @Test func semanticHitsCannotBypassUnifiedFilters() throws {
    let now = Date(timeIntervalSince1970: 1_800_000_000)
    let row = semanticRow("/project/docs/report.pdf", kind: .pdf, segment: .page, z: 3,
                          modified: now.timeIntervalSince1970 - 3 * 86400, size: 5_000_000)
    let result = try #require(CombinedSearchResult.merge(semantic: [row], files: []).first)
    var filters = DiskIndexFilters()
    filters.scope = "/project/docs"
    filters.type = "doc"
    filters.ext = "csv" // DiskIndex unions type: with ext:.
    filters.size = ">5mb"
    filters.mtime = "<7d"
    #expect(result.accepts(filters: filters, now: now))
    filters.scope = "/project/doc"
    #expect(!result.accepts(filters: filters, now: now))
    filters.scope = "/project/docs"
    filters.size = "1mb..4mb"
    #expect(!result.accepts(filters: filters, now: now))
    filters.size = "bad"
    #expect(!result.accepts(filters: filters, now: now))
    filters.size = ""
    filters.mtime = ">1w"
    #expect(!result.accepts(filters: filters, now: now))
    filters.mtime = ""
    filters.git = "modified"
    #expect(!result.accepts(filters: filters, now: now))
    let future = semanticRow("/project/docs/future.pdf", kind: .pdf, segment: .page, z: 3,
                             modified: now.timeIntervalSince1970 + 86400)
    let futureResult = try #require(CombinedSearchResult.merge(semantic: [future], files: []).first)
    filters.git = ""
    filters.mtime = "<7d"
    #expect(!futureResult.accepts(filters: filters, now: now))
}

@MainActor @Test func filePreviewDoesNotRequireSemanticResults() throws {
    let image = fileRow("/tmp/租房.png", sources: [.name])
    let imageWithText = fileRow("/tmp/截图.png", sources: [.content], matches: [try contentMatch(line: 1, text: "found text")])
    let pdf = fileRow("/tmp/lease.pdf", sources: [.name])
    let text = fileRow("/tmp/main.swift", sources: [.content], matches: [try contentMatch(line: 1, text: "found text")])
    let rows = CombinedSearchResult.merge(semantic: [], files: [image, imageWithText, pdf, text])
    #expect(rows.first { $0.id == image.id }?.needsFilePreview == true)
    #expect(rows.first { $0.id == imageWithText.id }?.needsFilePreview == true)
    #expect(rows.first { $0.id == pdf.id }?.needsFilePreview == true)
    #expect(rows.first { $0.id == text.id }?.needsFilePreview == false)
    let semantic = semanticRow(pdf.id, kind: .pdf, segment: .page, z: 3, location: 7)
    let merged = try #require(CombinedSearchResult.merge(semantic: [semantic], files: [pdf]).first)
    #expect(!merged.needsFilePreview) // The existing semantic preview still owns the matched page.
}

@MainActor private func semanticRow(_ path: String, kind: FileKind, segment: SegmentKind,
                                    z: Double? = nil, keyword: Int? = nil, location: Double? = nil,
                                    modified: Double = 1_800_000_000, size: Int64 = 100) -> ResultRow {
    ResultRow(SearchHit(path: path, kind: kind, score: 1, z: z, cosine: nil, keywordRank: keyword,
                        segment: segment, segmentID: 1, loc: location, locEnd: nil, excerpt: nil,
                        modified: modified, size: size, info: [:]))
}

@MainActor private func fileRow(_ path: String, sources: Set<DiskIndexMatchSource>,
                               kind: String = "file", matches: [DiskIndexMatch] = []) -> DiskIndexRow {
    DiskIndexRow(path: path, kind: kind, size: 100, modified: nil, git: nil, matches: matches, sources: sources)
}

private func contentMatch(line: Int, text: String) throws -> DiskIndexMatch {
    let data = try JSONSerialization.data(withJSONObject: ["line": line, "text": text, "col": 0, "ranges": [[0, 5]]])
    return try JSONDecoder().decode(DiskIndexMatch.self, from: data)
}
