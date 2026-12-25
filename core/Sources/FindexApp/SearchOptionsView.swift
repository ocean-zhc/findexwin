import AppKit
import DiskIndexKit
import SwiftUI
import UniformTypeIdentifiers

/// Advanced search controls live behind the one filter row, leaving the default search automatic.
struct SearchOptionsView: View {
    @Bindable var controller: SearchWindowController
    @Bindable var search: DiskIndexModel

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text(L("Search Options")).font(.headline)
                Spacer()
                Button(L("Reset")) {
                    search.filters = DiskIndexFilters()
                    controller.kindFilter = nil
                    controller.sourceFilter = nil
                    controller.setMode(.automatic)
                }.controlSize(.small)
            }
            Picker(L("Search"), selection: Binding(get: { search.mode }, set: { controller.setMode($0) })) {
                ForEach(DiskIndexMode.allCases) { mode in Text(mode.title).tag(mode) }
            }
            Text(L("Automatic combines meaning, file names and text. Choose another search only when you need its specific syntax."))
                .font(.system(size: 11)).foregroundStyle(.secondary)
            Divider()
            HStack(spacing: 8) {
                Text(L("In")).frame(width: 62, alignment: .trailing)
                TextField(L("All accessible disks"), text: $search.filters.scope)
                    .textFieldStyle(.roundedBorder).accessibilityLabel(L("Search folder"))
                    .onDrop(of: [UTType.fileURL], isTargeted: nil) { providers in
                        guard let provider = providers.first else { return false }
                        provider.loadDataRepresentation(forTypeIdentifier: UTType.fileURL.identifier) { data, _ in
                            guard let data, let url = URL(dataRepresentation: data, relativeTo: nil), url.isFileURL else { return }
                            let isFolder = (try? url.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) == true
                            let path = (isFolder ? url : url.deletingLastPathComponent()).path
                            Task { @MainActor in search.filters.scope = path }
                        }
                        return true
                    }
                Button(L("Choose…"), action: controller.chooseScope)
            }
            Grid(alignment: .leading, horizontalSpacing: 8, verticalSpacing: 10) {
                GridRow {
                    Text(L("Extensions")).gridColumnAlignment(.trailing)
                    TextField("rs,swift", text: $search.filters.ext)
                    Text(L("Size"))
                    TextField(">5mb", text: $search.filters.size).frame(width: 110)
                }
                GridRow {
                    Text(L("Modified"))
                    TextField("<7d", text: $search.filters.mtime)
                    Text("Git")
                    Picker(L("Git status"), selection: $search.filters.git) {
                        Text(L("Any status")).tag("")
                        ForEach(["modified", "staged", "untracked", "clean", "tracked", "ignored", "conflict"], id: \.self) {
                            Text(LT("Git status: \($0)")).tag($0)
                        }
                    }.labelsHidden().frame(width: 110).disabled(search.mode == .recent || search.mode == .meaning)
                }
            }.textFieldStyle(.roundedBorder)
            Toggle(L("Hide gitignored files"), isOn: $search.filters.hideIgnored)
                .disabled(search.mode == .recent || search.mode == .meaning)
            Divider()
            HStack(spacing: 16) {
                Picker(L("Case"), selection: $search.filters.caseMode) {
                    Text(L("Smart")).tag("smart"); Text(L("Sensitive")).tag("sensitive"); Text(L("Insensitive")).tag("insensitive")
                }
                Stepper(L("Context: \(search.filters.context)"), value: $search.filters.context, in: 0...8)
            }.disabled(search.mode == .meaning || search.mode == .recent)
            HStack {
                Toggle(L("Prefer recent files"), isOn: $search.filters.boost)
                Spacer()
                Button(L("Near a File…"), action: controller.chooseNear)
            }.disabled(search.mode == .recent || search.mode == .meaning || search.mode.searchesContent)
            if !search.filters.near.isEmpty {
                HStack {
                    Text(L("Near \(tildePath(search.filters.near))")).lineLimit(1).truncationMode(.middle)
                    Button { search.filters.near = "" } label: { Image(systemName: "xmark.circle") }.buttonStyle(.plain)
                }.font(.system(size: 11)).foregroundStyle(.secondary)
            }
            Divider()
            HStack {
                Button(L("Query syntax…")) { search.showsHelp = true }
                    .popover(isPresented: $search.showsHelp) { DiskIndexQueryHelpView() }
                Spacer()
                Button(L("Done")) { controller.showsFilters = false }
                    .keyboardShortcut(.defaultAction)
            }
        }
        .controlSize(.small).font(.system(size: 12))
        .padding(18).frame(width: 510)
    }
}

struct DiskIndexIndexStatusView: View {
    @Bindable var search: DiskIndexModel
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text(L("DiskIndex Index")).font(.headline)
                Spacer()
                if search.checkingStatus { ProgressView().controlSize(.small) }
                Button { search.refreshStatus() } label: { Image(systemName: "arrow.clockwise") }.help(L("Refresh Status"))
            }
            Text(search.statusLine).font(.system(size: 12)).textSelection(.enabled)
            if let status = search.status {
                LabeledContent(L("Folders"), value: (status.dirs ?? 0).formatted())
                LabeledContent(L("Index size"), value: ByteCountFormatter.string(
                    fromByteCount: Int64(status.indexBytes ?? 0) + Int64(status.contentBytes ?? 0), countStyle: .file))
                LabeledContent(L("Full Disk Access"), value: status.fullDiskAccess == true ? L("Available") : L("Not granted"))
            }
            Text(L("Names cover accessible disks; meaning search uses your Findex folders. Protected folders are skipped without Full Disk Access. Text coverage follows DiskIndex’s file-size and Git-ignore rules."))
                .font(.system(size: 11)).foregroundStyle(.secondary)
            Button(L("Open Privacy Settings…")) {
                if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles") {
                    NSWorkspace.shared.open(url)
                }
            }
            if let helper = DiskIndexClient.resolveExecutable() {
                Button(L("Show DiskIndex Helper")) { NSWorkspace.shared.activateFileViewerSelecting([helper]) }
                    .help(L("Locate the executable to add in Full Disk Access"))
            }
            Button(L("Show DiskIndex Index Folder")) {
                let folder = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/Findex/DiskIndex")
                NSWorkspace.shared.open(folder)
            }
            Text(L("The index is shared with the DiskIndex CLI. Closing this window leaves its daemon running. Content exclusions are in content-skip.txt in the index folder."))
                .font(.system(size: 11)).foregroundStyle(.secondary)
        }.padding(20).frame(width: 370)
    }


}

struct DiskIndexQueryHelpView: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(L("DiskIndex Query Syntax")).font(.headline)
            Text(L("Names forgive typos. Query mode accepts all DiskIndex filters and combines them in one search."))
                .font(.system(size: 12)).foregroundStyle(.secondary)
            Text("readme in:~/Developer\ntype:image size:>5mb mtime:<7d\next:swift grep:search\next:rs regex:fn\\s+\\w+\nsym:apply_dir\nsrc/**/*.{c,h} !test/ init\ngit:modified in:~/Developer/app")
                .font(.system(size: 12, design: .monospaced)).textSelection(.enabled)
            Text(L("Also: 'exact, ^prefix, suffix$, !exclude, re: for a name regex and path: for a path regex. Use Filters for folder paths containing spaces."))
                .font(.system(size: 11)).foregroundStyle(.secondary)
            Text(L("⌘F Search · ⌘R Refresh · ↑↓ Select · ↩ Open · ⌘↩ Reveal · ⌘Y Quick Look · ⌘C Copy file · ⌥⌘C Copy path"))
                .font(.system(size: 11)).foregroundStyle(.secondary)
        }.padding(20).frame(width: 420)
    }
}

struct DiskIndexMatchLinesView: View {
    let row: DiskIndexRow
    let search: DiskIndexModel
    var onOpenLine: ((Int) -> Void)? = nil

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(L("MATCHING LINES")).font(.system(size: 10, weight: .semibold)).foregroundStyle(.secondary)
            ForEach(Array(row.matches.enumerated()), id: \.offset) { _, match in matchView(match) }
            Text(L("Up to 20 matching lines per file. Open the file to see all matches."))
                .font(.system(size: 10)).foregroundStyle(.secondary)
        }
    }

    private func matchView(_ match: DiskIndexMatch) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Button {
                if let onOpenLine { onOpenLine(match.line) } else { search.open(row, line: match.line) }
            } label: {
                Text(match.isDefinition == true ? L("Line \(match.line) · definition") : L("Line \(match.line)"))
                    .font(.system(size: 11, weight: .medium))
            }.buttonStyle(.plain).foregroundStyle(Color.accentColor)
            if let before = match.before, !before.isEmpty {
                Text(before.joined(separator: "\n")).foregroundStyle(.secondary)
            }
            Text(highlightedLine(match))
                .padding(.vertical, 2).frame(maxWidth: .infinity, alignment: .leading)
                .background(Color.accentColor.opacity(0.09))
            if let after = match.after, !after.isEmpty {
                Text(after.joined(separator: "\n")).foregroundStyle(.secondary)
            }
        }.font(.system(size: 11, design: .monospaced)).textSelection(.enabled)
    }

    private func highlightedLine(_ match: DiskIndexMatch) -> AttributedString {
        var text = AttributedString(match.text)
        let bytes = match.text.utf8
        for range in match.ranges where range.count == 2 && range[0] >= 0 && range[1] >= range[0] && range[1] <= bytes.count {
            let lower = bytes.index(bytes.startIndex, offsetBy: range[0])
            let upper = bytes.index(bytes.startIndex, offsetBy: range[1])
            guard let start = String.Index(lower, within: match.text), let end = String.Index(upper, within: match.text),
                  let a = AttributedString.Index(start, within: text), let b = AttributedString.Index(end, within: text) else { continue }
            text[a..<b].foregroundColor = Color.accentColor
            text[a..<b].font = .system(size: 11, weight: .semibold, design: .monospaced)
        }
        return text
    }

}
