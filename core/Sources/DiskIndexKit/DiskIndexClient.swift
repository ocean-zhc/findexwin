import Foundation
#if canImport(Darwin)
import Darwin
#endif

/// Owns only a stdio proxy. The shared DiskIndex daemon and its index survive closing this client.
public actor DiskIndexClient {
    private struct Pending {
        let continuation: CheckedContinuation<DiskIndexResponse, any Error>
        let timeout: Task<Void, Never>
    }

    private let executableURL: URL?
    private let timeout: TimeInterval
    private let writer = DispatchQueue(label: "Findex.DiskIndex.stdin")
    private var process: Process?
    private var input: FileHandle?
    private var output: FileHandle?
    private var reader: Task<Void, Never>?
    private var generation = UUID()
    private var buffer = Data()
    private var pending: [String: Pending] = [:]

    public init(executableURL: URL? = nil, timeout: TimeInterval = 15) {
        self.executableURL = executableURL
        self.timeout = timeout.isFinite && timeout > 0 ? timeout : 15
    }

    deinit {
        reader?.cancel()
        output?.readabilityHandler = nil
        if let process, process.isRunning { process.terminate() }
        try? input?.close()
        try? output?.close()
        for request in pending.values {
            request.timeout.cancel()
            request.continuation.resume(throwing: DiskIndexError.connectionClosed)
        }
    }

    public func request(_ request: DiskIndexRequest) async throws -> DiskIndexResponse {
        try Task.checkCancellation()
        let id = UUID().uuidString
        let data = try request.encoded(id: id)
        try startIfNeeded()
        return try await withTaskCancellationHandler {
            try Task.checkCancellation()
            return try await withCheckedThrowingContinuation { continuation in
                let timer = Task { [weak self, timeout] in
                    do { try await Task.sleep(for: .seconds(timeout)) } catch { return }
                    await self?.timedOut(id)
                }
                pending[id] = Pending(continuation: continuation, timeout: timer)
                do {
                    guard let input else { throw DiskIndexError.connectionClosed }
                    #if canImport(Darwin)
                    // Each queued write owns its descriptor: closing/reopening a connection cannot reuse it.
                    let descriptor = fcntl(input.fileDescriptor, F_DUPFD_CLOEXEC, 0)
                    guard descriptor != -1 else { throw DiskIndexError.connectionClosed }
                    let writingHandle = FileHandle(fileDescriptor: descriptor, closeOnDealloc: true)
                    guard fcntl(descriptor, F_SETNOSIGPIPE, 1) != -1 else {
                        try? writingHandle.close()
                        throw DiskIndexError.connectionClosed
                    }
                    #else
                    let writingHandle = input
                    #endif
                    let generation = generation
                    writer.async { [weak self] in
                        #if canImport(Darwin)
                        defer { try? writingHandle.close() }
                        #endif
                        do {
                            try writingHandle.write(contentsOf: data)
                        } catch {
                            Task { await self?.writeFailed(generation: generation) }
                        }
                    }
                } catch {
                    reset(throwing: DiskIndexError.connectionClosed)
                }
            }
        } onCancel: {
            Task { await self.cancel(id) }
        }
    }

    /// Disconnects this app's proxy without sending `stop` to the shared daemon.
    public func close() {
        reset(throwing: DiskIndexError.connectionClosed)
    }

    /// Used by settings to explain which helper will run, without launching or indexing anything.
    public static func resolveExecutable() -> URL? {
        let source = URL(fileURLWithPath: #filePath)
        let repository = source.deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        let candidates: [URL] = [
            Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/findex-index"),
            Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/findex-index"),
            repository.appendingPathComponent("indexer/target/release/findex-index"),
            FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".local/bin/findex-index"),
        ]
        return candidates.first { FileManager.default.isExecutableFile(atPath: $0.path) }
    }

    private func startIfNeeded() throws {
        if let process, process.isRunning { return }
        if process != nil { reset(throwing: DiskIndexError.connectionClosed) }
        guard let executable = executableURL ?? Self.resolveExecutable(),
              FileManager.default.isExecutableFile(atPath: executable.path) else { throw DiskIndexError.unavailable }
        let process = Process()
        let stdin = Pipe()
        let stdout = Pipe()
        #if canImport(Darwin)
        // A proxy can exit between isRunning and write; do not let its broken pipe terminate the app.
        guard fcntl(stdin.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1) != -1 else {
            throw DiskIndexError.launch(String(cString: strerror(errno)))
        }
        #endif
        process.executableURL = executable
        process.arguments = ["stdio"]
        var env = ProcessInfo.processInfo.environment
        if env["FINDEX_INDEX_DIR"]?.isEmpty ?? true {
            env["FINDEX_INDEX_DIR"] = FileManager.default.homeDirectoryForCurrentUser
                .appendingPathComponent("Library/Application Support/Findex/DiskIndex").path
        }
        process.environment = env
        process.standardInput = stdin
        process.standardOutput = stdout
        process.standardError = FileHandle.nullDevice
        let (stream, continuation) = AsyncStream<Data>.makeStream()
        stdout.fileHandleForReading.readabilityHandler = { handle in
            #if canImport(Darwin)
            var bytes = [UInt8](repeating: 0, count: 65_536)
            let count = Darwin.read(handle.fileDescriptor, &bytes, bytes.count)
            let data = count > 0 ? Data(bytes.prefix(count)) : Data()
            #else
            let data = handle.availableData
            #endif
            if data.isEmpty {
                handle.readabilityHandler = nil
                continuation.finish()
            } else {
                continuation.yield(data)
            }
        }
        do {
            try process.run()
        } catch {
            stdout.fileHandleForReading.readabilityHandler = nil
            continuation.finish()
            throw DiskIndexError.launch(error.localizedDescription)
        }
        let generation = UUID()
        self.generation = generation
        self.process = process
        input = stdin.fileHandleForWriting
        output = stdout.fileHandleForReading
        reader = Task { [weak self] in
            for await data in stream {
                guard !Task.isCancelled else { return }
                await self?.receive(data, generation: generation)
            }
            await self?.ended(generation: generation)
        }
    }

    private func receive(_ data: Data, generation: UUID) {
        guard self.generation == generation else { return }
        buffer.append(data)
        // A corrupt helper must not grow the app's memory without a JSON line boundary.
        guard buffer.count <= 32 * 1_024 * 1_024 else {
            reset(throwing: DiskIndexError.invalidResponse)
            return
        }
        while let newline = buffer.firstIndex(of: 0x0A) {
            let line = Data(buffer[..<newline])
            buffer.removeSubrange(...newline)
            if line.isEmpty { continue }
            guard let response = try? JSONDecoder().decode(DiskIndexResponse.self, from: line),
                  let id = response.id else {
                reset(throwing: DiskIndexError.invalidResponse)
                return
            }
            // A cancelled request can finish on the shared daemon; its answer is discarded.
            guard let request = pending.removeValue(forKey: id) else { continue }
            request.timeout.cancel()
            if response.ok {
                request.continuation.resume(returning: response)
            } else {
                request.continuation.resume(throwing: DiskIndexError.backend(response.error ?? "DiskIndex could not complete the request."))
            }
        }
    }

    private func ended(generation: UUID) {
        guard self.generation == generation else { return }
        reset(throwing: buffer.isEmpty ? DiskIndexError.connectionClosed : DiskIndexError.invalidResponse)
    }

    private func timedOut(_ id: String) {
        guard pending[id] != nil else { return }
        reset(throwing: DiskIndexError.timeout)
    }

    private func writeFailed(generation: UUID) {
        guard self.generation == generation else { return }
        reset(throwing: DiskIndexError.connectionClosed)
    }

    private func cancel(_ id: String) {
        guard let request = pending.removeValue(forKey: id) else { return }
        request.timeout.cancel()
        request.continuation.resume(throwing: CancellationError())
        // A slow grep is serial on a socket: a fresh proxy gives the next search its own connection.
        if pending.isEmpty { reset(throwing: CancellationError()) }
    }

    private func reset(throwing error: any Error) {
        generation = UUID()
        reader?.cancel()
        reader = nil
        output?.readabilityHandler = nil
        if let process, process.isRunning { process.terminate() }
        try? input?.close()
        try? output?.close()
        input = nil
        output = nil
        process = nil
        buffer.removeAll(keepingCapacity: false)
        let requests = pending.values
        pending.removeAll()
        for request in requests {
            request.timeout.cancel()
            request.continuation.resume(throwing: error)
        }
    }
}
