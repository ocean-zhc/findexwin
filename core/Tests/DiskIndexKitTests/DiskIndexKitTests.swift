import Foundation
import Testing
@testable import DiskIndexKit

@Test func requestPreservesPathsAndPatterns() throws {
    var request = DiskIndexRequest(op: "grep", q: "git:modified")
    request.scope = "/tmp/项目 with spaces"
    request.pattern = "hello\n\"world\"\\s+"
    request.caseMode = "smart"
    request.perFile = 7
    request.offset = 0
    let data = try request.encoded(id: "request-1")
    let object = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
    #expect(object["in"] as? String == request.scope)
    #expect(object["pattern"] as? String == request.pattern)
    #expect(object["case"] as? String == "smart")
    #expect(object["per_file"] as? Int == 7)
    #expect(object["offset"] as? Int == 0)
    #expect(data.filter { $0 == 0x0A }.count == 1)
    request.limit = 0
    #expect(throws: DiskIndexError.self) { try request.encoded(id: "bad") }
}

@Test func decodeNamesContentAndIndexStatus() throws {
    let names = try decode(#"{"ok":true,"id":"a","next":50,"took_us":91,"hits":[{"path":"/tmp/main.rs","kind":"file","size":1024,"mtime":1760000000,"score":97,"git":"modified"}]}"#)
    #expect(names.next == 50)
    #expect(names.tookUS == 91)
    #expect(names.hits?.first?.git == "modified")
    let content = try decode(#"{"ok":true,"id":"b","source":"index","complete":false,"indexing":4,"files":[{"path":"/tmp/例.swift","matches":[{"line":8,"text":"let 例 = 1","col":4,"ranges":[[4,7]],"def":true,"before":["// context"],"after":[""]}]}],"next":17}"#)
    #expect(content.complete == false)
    #expect(content.files?.first?.matches.first?.ranges == [[4, 7]])
    #expect(content.files?.first?.matches.first?.isDefinition == true)
    let status = try decode(#"{"ok":true,"id":"c","entries":100,"dirs":10,"overlay":3,"removed":1,"event_id":4,"index_bytes":4096,"content_docs":8,"content_segments":2,"content_bytes":512,"content_pending":6,"full_disk_access":false,"owner":true}"#)
    #expect(status.entries == 100)
    #expect(status.contentPending == 6)
    #expect(status.fullDiskAccess == false)
    #expect(status.indexBytes == 4096)
    let git = try decode(#"{"ok":true,"read":true,"root":"/tmp/repo","changed":3}"#)
    if case .gitReady(let ready) = git.read { #expect(ready) }
    else { Issue.record("Expected a git readiness flag") }
}

@Test func stdioFramesConcurrentAndUnicodeResponses() async throws {
    let fixture = try FakeHelper()
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url)
    async let first = client.request(DiskIndexRequest(op: "fragment", q: "中文"))
    async let second = client.request(DiskIndexRequest(op: "search", q: "two"))
    let responses = try await [first, second]
    #expect(responses[0].hits?.first?.path == "/tmp/中文")
    #expect(responses[1].hits?.first?.path == "/tmp/two")
    #expect(responses[0].id != responses[1].id)
    await client.close()
}

@Test func backendErrorDoesNotDisconnect() async throws {
    let fixture = try FakeHelper()
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url)
    do {
        _ = try await client.request(DiskIndexRequest(op: "error"))
        Issue.record("Expected a backend error")
    } catch DiskIndexError.backend(let message) {
        #expect(message == "indexing: first run")
    }
    let result = try await client.request(DiskIndexRequest(op: "ping"))
    #expect(result.ok)
    await client.close()
}

@Test func timeoutReconnectsWithoutKillingSharedServices() async throws {
    let fixture = try FakeHelper()
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url, timeout: 0.8)
    do {
        _ = try await client.request(DiskIndexRequest(op: "wait"))
        Issue.record("Expected a timeout")
    } catch DiskIndexError.timeout {}
    let result = try await client.request(DiskIndexRequest(op: "ping"))
    #expect(result.ok)
    await client.close()
}

@Test func cancellationDiscardsLateReply() async throws {
    let fixture = try FakeHelper()
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url)
    let request = Task { try await client.request(DiskIndexRequest(op: "briefWait")) }
    try await Task.sleep(for: .milliseconds(60))
    request.cancel()
    do {
        _ = try await request.value
        Issue.record("Expected cancellation")
    } catch is CancellationError {}
    let result = try await client.request(DiskIndexRequest(op: "ping"))
    #expect(result.ok)
    await client.close()
}

@Test(arguments: ["malformed", "partial", "exit"])
func brokenStreamReconnects(operation: String) async throws {
    let fixture = try FakeHelper()
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url)
    do {
        _ = try await client.request(DiskIndexRequest(op: operation))
        Issue.record("Expected a transport error")
    } catch DiskIndexError.invalidResponse {
        #expect(operation != "exit")
    } catch DiskIndexError.connectionClosed {
        #expect(operation == "exit")
    }
    let result = try await client.request(DiskIndexRequest(op: "ping"))
    #expect(result.ok)
    await client.close()
}

@Test func closeResumesOutstandingRequests() async throws {
    let fixture = try FakeHelper()
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url)
    let request = Task { try await client.request(DiskIndexRequest(op: "wait")) }
    try await Task.sleep(for: .milliseconds(60))
    await client.close()
    do {
        _ = try await request.value
        Issue.record("Expected a closed connection")
    } catch DiskIndexError.connectionClosed {}
}

@Test func exitingProxyCannotRaiseSIGPIPE() async throws {
    let fixture = try FakeHelper()
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url)
    for _ in 0..<10 {
        _ = try await client.request(DiskIndexRequest(op: "exitAfterReply"))
        do { _ = try await client.request(DiskIndexRequest(op: "ping")) }
        catch DiskIndexError.connectionClosed {}
        await client.close()
    }
}

@Test func fullInputPipeStillTimesOutAndReconnects() async throws {
    let fixture = try FakeHelper(stalls: true)
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url, timeout: 0.8)
    let clock = ContinuousClock()
    let start = clock.now
    do {
        _ = try await client.request(fullPipeRequest())
        Issue.record("Expected timeout while the helper refuses to read")
    } catch DiskIndexError.timeout {}
    #expect(start.duration(to: clock.now) < .seconds(3))
    try fixture.resumeReading()
    // The old writer's failure must not close this new generation of the connection.
    let response = try await client.request(DiskIndexRequest(op: "ping"))
    #expect(response.ok)
    await client.close()
}

@Test func fullInputPipeStillCancels() async throws {
    let fixture = try FakeHelper(stalls: true)
    defer { fixture.remove() }
    let client = DiskIndexClient(executableURL: fixture.url)
    let request = Task { try await client.request(fullPipeRequest()) }
    try await Task.sleep(for: .milliseconds(150))
    let clock = ContinuousClock()
    let start = clock.now
    request.cancel()
    do {
        _ = try await request.value
        Issue.record("Expected cancellation while the helper refuses to read")
    } catch is CancellationError {}
    #expect(start.duration(to: clock.now) < .seconds(2))
    await client.close()
}

private func decode(_ json: String) throws -> DiskIndexResponse {
    try JSONDecoder().decode(DiskIndexResponse.self, from: Data(json.utf8))
}

private func fullPipeRequest() throws -> DiskIndexRequest {
    var request = DiskIndexRequest(q: "")
    let overhead = try request.encoded(id: String(repeating: "x", count: 36)).count
    // One newline beyond the 64 KiB JSON limit is enough to exceed macOS's expanded pipe capacity.
    request.q = String(repeating: "x", count: 65_537 - overhead)
    return request
}

private struct FakeHelper {
    let directory: URL
    let url: URL

    init(stalls: Bool = false) throws {
        directory = FileManager.default.temporaryDirectory.appendingPathComponent("DiskIndexKitTests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        url = directory.appendingPathComponent("findex-index")
        try Self.script.write(to: url, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: url.path)
        if stalls { try Data().write(to: url.appendingPathExtension("stall")) }
    }

    func remove() { try? FileManager.default.removeItem(at: directory) }
    func resumeReading() throws { try FileManager.default.removeItem(at: url.appendingPathExtension("stall")) }

    static let script = #"""
    #!/usr/bin/python3
    import json, os, sys, time
    assert sys.argv[1:] == ["stdio"]
    if os.path.exists(sys.argv[0] + ".stall"): time.sleep(10)
    for line in sys.stdin:
        request = json.loads(line)
        op = request["op"]
        if op == "wait": time.sleep(2)
        if op == "briefWait": time.sleep(.15)
        if op == "exit": sys.exit(0)
        if op == "partial":
            os.write(1, b'{"ok":true')
            sys.exit(0)
        if op == "malformed":
            os.write(1, b'not-json\n')
            continue
        response = {"ok": True, "id": request["id"]}
        if op == "error": response.update(ok=False, error="indexing: first run")
        if op in ("search", "fragment"):
            response["hits"] = [{"path": "/tmp/" + request["q"], "kind": "file", "size": 1, "mtime": 0, "score": 10}]
        encoded = (json.dumps(response, ensure_ascii=False) + "\n").encode()
        if op == "fragment":
            for byte in encoded: os.write(1, bytes([byte]))
        else: os.write(1, encoded)
        if op == "exitAfterReply": sys.exit(0)
    """#
}
