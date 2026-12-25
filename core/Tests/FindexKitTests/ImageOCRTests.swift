#if canImport(AppKit)
import AppKit
import Foundation
import Testing
@testable import FindexKit

@Suite struct ImageOCRTests {
    @Test func ordinaryPicturesKeepSearchableWordsWithoutTextVectors() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("FindexOCR-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let image = try makeNotice(in: folder)
        #expect(!Rules.isScreenshot(image))
        let store = try IndexStore(directory: folder.appendingPathComponent("index"))
        let id = try store.insert(candidate(image))
        let embedder = FakeEmbedder()
        let indexer = try Indexer(store: store, options: IndexOptions(), makeEmbedder: { embedder })
        #expect(try indexer.run() == ["done": 1])
        #expect((try store.info(of: id)["ocr_chars"].flatMap(Int.init) ?? 0) > 0)
        let searcher = try Searcher(store: store, loadVectors: false)
        #expect(try searcher.search("不养宠物", queryVector: nil).first?.path == image.path)
        #expect(try store.counts().vectors == 1)
        #expect(embedder.texts == 0)
    }

    @Test func oldPicturesAreQueuedOnceButSkippedAndFailedOnesAreKept() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("FindexOCR-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let store = try IndexStore(directory: folder)
        let old = try store.insert(candidate(folder.appendingPathComponent("old.png")))
        try store.addSegment(file: old, kind: .image, modality: .image, vector: FakeEmbedder.vector(for: "old"))
        try store.finish(old, state: "done", info: ["width": "800", "height": "600"])
        let small = try store.insert(candidate(folder.appendingPathComponent("icon.png")))
        try store.finish(small, state: "skipped", detail: "small image 16×16")
        let failed = try store.insert(candidate(folder.appendingPathComponent("broken.png")))
        try store.finish(failed, state: "failed", detail: "unreadable")
        let recognized = try store.insert(candidate(folder.appendingPathComponent("new.png")))
        try store.finish(recognized, state: "done", info: ["ocr_chars": "0"])
        #expect(try store.readAgainOnce() == 1)
        #expect(try store.pending(limit: nil).map(\.id) == [old])
        #expect(try store.readAgainOnce() == 0)
        let states = Dictionary(uniqueKeysWithValues: try store.files(under: [folder.path]).map { ($0.id, $0.state) })
        #expect(states[small] == "skipped" && states[failed] == "failed" && states[recognized] == "done")
    }

    private func candidate(_ url: URL) -> Candidate {
        Candidate(path: url.path, kind: .image, size: 1, mtime: 1, inode: 1, device: 1)
    }

    @Test func contentSearchMatchesOCRAndExcludesFileNamesAndVectors() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("FindexOCR-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let store = try IndexStore(directory: folder)
        let nameOnly = try store.insert(candidate(folder.appendingPathComponent("不养宠物.png")))
        let notice = try store.insert(candidate(folder.appendingPathComponent("notice.png")))
        for id in [nameOnly, notice] {
            try store.addSegment(file: id, kind: .image, modality: .image, vector: FakeEmbedder.vector(for: "notice"))
            try store.finish(id, state: "done")
        }
        try store.addSegment(file: notice, kind: .ocr, modality: .text, text: "不养宠物 · 中介勿扰")
        let searcher = try Searcher(store: store, loadVectors: false)
        let all = try searcher.search("不养宠物", queryVector: nil)
        #expect(Set(all.map(\.path)) == Set(["不养宠物.png", "notice.png"].map { folder.appendingPathComponent($0).path }))
        let content = try searcher.search("不养宠物", queryVector: FakeEmbedder.vector(for: "notice"), contentOnly: true)
        #expect(content.map(\.path) == [folder.appendingPathComponent("notice.png").path])
        #expect(content.first?.segment == .ocr && content.first?.keywordRank == 1)
        #expect(!searcher.vectorsLoaded)
    }

    private func makeNotice(in folder: URL) throws -> URL {
        let context = try #require(CGContext(data: nil, width: 1200, height: 400, bitsPerComponent: 8, bytesPerRow: 0,
                                             space: CGColorSpaceCreateDeviceRGB(),
                                             bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setFillColor(CGColor.white)
        context.fill(CGRect(x: 0, y: 0, width: 1200, height: 400))
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        ("不养宠物 · 中介勿扰" as NSString).draw(at: NSPoint(x: 60, y: 220), withAttributes: [
            .font: NSFont.systemFont(ofSize: 64), .foregroundColor: NSColor.black,
        ])
        ("Findex OCR rental notice" as NSString).draw(at: NSPoint(x: 60, y: 100), withAttributes: [
            .font: NSFont.systemFont(ofSize: 48), .foregroundColor: NSColor.black,
        ])
        NSGraphicsContext.restoreGraphicsState()
        let image = try #require(context.makeImage())
        let url = folder.appendingPathComponent("notice.png")
        try ImageExtractor.write(image, to: url, png: true)
        return url
    }
}
#endif
