import AppKit
import FindexKit
import SwiftUI

/// A file appears once, with the evidence from every search that found it.
struct CombinedResultsView: View {
    @Bindable var controller: SearchWindowController
    let model: AppModel
    let app: AppController

    var body: some View {
        VStack(spacing: 0) {
            if let error = controller.files.displayError {
                HStack(spacing: 10) {
                    Image(systemName: "exclamationmark.circle").foregroundStyle(.secondary)
                    Text(error).font(.system(size: 11)).foregroundStyle(.secondary).lineLimit(2)
                    Spacer(minLength: 0)
                    Button(L("Retry")) { controller.files.run(immediate: true) }.controlSize(.small)
                }.padding(.horizontal, 16).padding(.vertical, 8)
                Divider()
            }
            HStack(spacing: 0) {
                results.frame(maxWidth: .infinity, maxHeight: .infinity)
                if controller.showsPreview, let row = controller.selectedResult {
                    Divider()
                    detail(row).frame(width: 324)
                }
            }
        }
    }

    @ViewBuilder private var results: some View {
        if controller.results.isEmpty {
            emptyState
        } else {
            VStack(spacing: 0) {
                ScrollViewReader { proxy in
                    List(selection: $controller.selection) {
                        ForEach(controller.results) { row in
                            resultRow(row).tag(row.id).listRowSeparator(.hidden)
                        }
                    }
                    .listStyle(.inset)
                    .onChange(of: controller.selection) { _, selected in
                        if let selected { proxy.scrollTo(selected) }
                    }
                }
                if controller.files.next != nil || !controller.search.results.weaker.isEmpty {
                    HStack(spacing: 16) {
                        if controller.files.next != nil {
                            Button(controller.files.searching ? L("Loading…") : L("Load More")) { controller.files.loadMore() }
                                .disabled(controller.files.searching)
                        }
                        if !controller.search.results.weaker.isEmpty,
                           (controller.files.mode == .automatic || controller.files.mode == .meaning) {
                            Button(controller.search.showWeaker ? L("Hide Weaker Matches") : L("Show Weaker Matches")) {
                                controller.search.showWeaker.toggle()
                            }
                        }
                    }.controlSize(.small).padding(10)
                }
            }
        }
    }

    private var emptyState: some View {
        VStack(spacing: 12) {
            if controller.searching { ProgressView().controlSize(.small) }
            else if isHome, let icon = Brand.homeIcon {
                Image(nsImage: icon)
                    .resizable()
                    .aspectRatio(contentMode: .fit)
                    .frame(width: 72, height: 72)
                    .accessibilityHidden(true)
            }
            else {
                Image(systemName: "magnifyingglass").font(.system(size: 32, weight: .medium)).foregroundStyle(Brand.gradient)
            }
            Text(emptyTitle).font(.system(size: 19, weight: .semibold))
            Text(emptyMessage).font(.system(size: 13)).foregroundStyle(.secondary)
                .multilineTextAlignment(.center).frame(maxWidth: 440)
            if isHome {
                HStack(spacing: 10) {
                    if controller.recentSearches.isEmpty {
                        Button(L("invoice")) { controller.query = L("invoice") }
                        Button(L("a sunset by the sea")) { controller.query = L("a sunset by the sea") }
                        Button(L("Recent files")) { controller.setMode(.recent) }
                    } else {
                        ForEach(controller.recentSearches, id: \.self) { recent in
                            Button { controller.query = recent } label: {
                                Text(recent).lineLimit(1).truncationMode(.tail)
                            }
                            .help(recent)
                            .contextMenu {
                                Button(L("Remove from Recent Searches")) { controller.removeRecentSearch(recent) }
                                Divider()
                                Button(L("Clear Recent Searches")) { controller.clearRecentSearches() }
                            }
                        }
                    }
                }
                .controlSize(.small)
                .frame(maxWidth: 560)
                .padding(.top, 4)
                if !model.hasFolders {
                    Button(L("Add Folders for Meaning Search…")) { app.chooseFolders() }
                        .buttonStyle(.link).font(.system(size: 12)).padding(.top, 8)
                }
            } else if !controller.searching, controller.kindFilter != nil || controller.sourceFilter != nil {
                Button(L("Show All Matches")) { controller.kindFilter = nil; controller.sourceFilter = nil }
            }
            if controller.files.next != nil {
                Button(controller.files.searching ? L("Loading…") : L("Load More Files")) { controller.files.loadMore() }
                    .disabled(controller.files.searching).controlSize(.small)
            }
        }
        .padding(24).frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var isHome: Bool {
        controller.query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && (controller.files.mode == .automatic || controller.files.mode == .meaning)
    }

    private var emptyTitle: String {
        if controller.searching { return L("Searching…") }
        if isHome { return L("Find a file, however you remember it") }
        if controller.files.mode == .recent { return L("No recent files yet") }
        if controller.files.next != nil { return L("No matches in the loaded results") }
        return L("No matching files")
    }

    private var emptyMessage: String {
        if controller.searching { return L("File names and text can arrive while meaning search warms up.") }
        if isHome { return L("Search a name, words in a document, or describe what you’re looking for.") }
        if controller.files.mode == .recent { return L("Files you open here and recent Git work appear here.") }
        if controller.files.next != nil { return L("Load more files, or clear the type and match filters.") }
        return L("Try fewer filters, a shorter phrase, or words you remember from the file.")
    }

    private func resultRow(_ row: CombinedSearchResult) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(alignment: .top, spacing: 10) {
                ThumbnailView(url: row.url, side: 40, iconOnly: row.kind == .code || row.kind == .folders || row.kind == .other)
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(row.title).font(.system(size: 13, weight: .semibold)).lineLimit(1).truncationMode(.middle)
                        if let place = row.semantic?.place { PlaceBadge(text: place) }
                        if let git = row.file?.git {
                            Text(LT("Git status: \(git)")).font(.system(size: 10)).foregroundStyle(.secondary)
                        }
                        Spacer(minLength: 0)
                    }
                    Text(row.folder).font(.system(size: 11)).foregroundStyle(.secondary).lineLimit(1).truncationMode(.head)
                    if let match = row.file?.matches.first {
                        Text("\(match.line): \(match.text.trimmingCharacters(in: .whitespaces))")
                            .font(.system(size: 11, design: .monospaced)).foregroundStyle(.secondary).lineLimit(1)
                    } else if let excerpt = row.semantic?.excerpt {
                        Text(highlighted(excerpt, size: 11)).font(.system(size: 11)).foregroundStyle(.secondary).lineLimit(1)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(FileDragArea(url: row.url, openTitle: row.semantic?.openTitle ?? L("Open"),
                                  onClick: { controller.select(row) },
                                  onOpen: { controller.select(row); controller.open(row) },
                                  onOpenWith: { controller.select(row); controller.open(row, withApplicationAt: $0) },
                                  onReveal: { controller.reveal(row) },
                                  onCopy: { controller.copy(row, pathOnly: $0) },
                                  onDrag: { controller.session.recordRecentSearch() }))
            sourceBadges(row).padding(.leading, 50)
        }
        .padding(.vertical, 6)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(L("\(row.name), \(row.kind.title), \(row.folder)"))
    }

    private func sourceBadges(_ row: CombinedSearchResult) -> some View {
        HStack(spacing: 5) {
            if row.sources.isEmpty, row.semantic != nil {
                Text(L("Weak suggestion")).font(.system(size: 10)).foregroundStyle(.secondary)
            }
            ForEach(SearchMatchSource.allCases.filter(row.sources.contains)) { source in
                let selected = controller.sourceFilter == source
                Button {
                    controller.sourceFilter = selected ? nil : source
                } label: {
                    Label(source.title, systemImage: source.symbol)
                        .font(.system(size: 10, weight: .medium))
                        .padding(.horizontal, 6).padding(.vertical, 2)
                        .background(Capsule().fill(selected ? Color.accentColor.opacity(0.16) : Color.primary.opacity(0.06)))
                }
                .buttonStyle(.plain)
                .foregroundStyle(selected ? AnyShapeStyle(Color.accentColor) : AnyShapeStyle(.secondary))
                .help(L("Show files matched by \(source.title.lowercased())"))
            }
        }
    }

    private func detail(_ row: CombinedSearchResult) -> some View {
        CombinedResultDetail(row: row, session: controller.session,
                             open: { controller.open(row) },
                             openWith: { controller.open(row, withApplicationAt: $0) },
                             reveal: { controller.reveal(row) },
                             quickLook: { controller.toggleQuickLook() })
    }
}

/// Both windows use the same preview and file actions; the panel supplies a shorter picture box.
struct CombinedResultDetail: View {
    let row: CombinedSearchResult
    let session: SearchSession
    var imageSize = CGSize(width: 292, height: 220)
    var fileImageSize = FilePreviewPicture.size
    let open: () -> Void
    var openWith: ((URL) -> Void)? = nil
    var beforeChoosingOther: (() -> Void)? = nil
    let reveal: () -> Void
    let quickLook: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let semantic = row.semantic {
                    PreviewPane(row: semantic, imageSize: imageSize,
                                open: open, reveal: reveal)
                    HStack(spacing: 8) {
                        PreviewActions(row: semantic, open: open, reveal: reveal)
                        moreMenu.controlSize(.small)
                    }
                } else {
                    if row.needsFilePreview {
                        FilePreviewPicture(url: row.url, size: fileImageSize, open: open,
                                           quickLook: quickLook)
                            .id(row.id)
                    }
                    HStack(spacing: 10) {
                        ThumbnailView(url: row.url, side: 40, iconOnly: true)
                        Text(row.title).font(.system(size: 14, weight: .semibold)).lineLimit(2)
                    }
                    Text(tildePath(row.url.path)).font(.system(size: 11)).foregroundStyle(.secondary).textSelection(.enabled)
                    if let modified = row.file?.modified {
                        Text(L("Modified \(modified.formatted(Date.FormatStyle(date: .abbreviated, time: .shortened).locale(Localization.shared.locale)))"))
                            .font(.system(size: 11)).foregroundStyle(.secondary)
                    }
                    HStack(spacing: 8) {
                        Button(L("Open"), action: open).help(L("Open (↩)"))
                        Button(L("Reveal"), action: reveal).help(L("Reveal in Finder (⌘↩)"))
                        Button(action: quickLook) { Image(systemName: "eye") }.help(L("Quick Look (⌘Y)"))
                        moreMenu
                    }.controlSize(.small)
                }
                HStack(spacing: 5) {
                    ForEach(SearchMatchSource.allCases.filter(row.sources.contains)) { source in
                        let selected = session.sourceFilter == source
                        Button { session.sourceFilter = selected ? nil : source } label: {
                            Label(source.title, systemImage: source.symbol)
                                .font(.system(size: 10, weight: .medium))
                                .padding(.horizontal, 6).padding(.vertical, 2)
                                .background(Capsule().fill(selected ? Color.accentColor.opacity(0.16) : Color.primary.opacity(0.06)))
                        }
                        .buttonStyle(.plain)
                        .foregroundStyle(selected ? AnyShapeStyle(Color.accentColor) : AnyShapeStyle(.secondary))
                    }
                }
                if let file = row.file, !file.matches.isEmpty {
                    Divider()
                    DiskIndexMatchLinesView(row: file, search: session.files,
                                          onOpenLine: { session.open(file, line: $0) })
                }
            }.padding(16).frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(maxHeight: .infinity)
        .background(Color.primary.opacity(0.025))
    }

    private var moreMenu: some View {
        DetailMoreButton(
            url: row.url,
            beforeChoosingOther: beforeChoosingOther,
            onOpenWith: { appURL in
                if let openWith { openWith(appURL) } else { session.open(row, withApplicationAt: appURL) }
            },
            onCopyFile: { copy(pathOnly: false) },
            onCopyPath: { copy(pathOnly: true) },
            onScopeParent: { session.files.filters.scope = row.url.deletingLastPathComponent().path }
        )
        .fixedSize()
    }

    private func copy(pathOnly: Bool) {
        session.copy(row, pathOnly: pathOnly)
    }
}

private struct DetailMoreButton: NSViewRepresentable {
    let url: URL
    let beforeChoosingOther: (() -> Void)?
    let onOpenWith: (URL) -> Void
    let onCopyFile: () -> Void
    let onCopyPath: () -> Void
    let onScopeParent: () -> Void

    func makeCoordinator() -> Coordinator { Coordinator(parent: self) }

    func makeNSView(context: Context) -> NSButton {
        let image = NSImage(systemSymbolName: "ellipsis", accessibilityDescription: L("More")) ?? NSImage()
        let button = NSButton(image: image, target: context.coordinator, action: #selector(Coordinator.showMenu(_:)))
        button.bezelStyle = .accessoryBarAction
        button.isBordered = false
        button.controlSize = .small
        button.toolTip = L("More")
        button.setAccessibilityLabel(L("More"))
        return button
    }

    func updateNSView(_ button: NSButton, context: Context) {
        context.coordinator.parent = self
        button.toolTip = L("More")
        button.setAccessibilityLabel(L("More"))
    }

    final class Coordinator: NSObject {
        var parent: DetailMoreButton

        init(parent: DetailMoreButton) {
            self.parent = parent
        }

        @objc func showMenu(_ sender: NSButton) {
            let menu = NSMenu()
            menu.addItem(OpenWith.menuItem(
                for: parent.url,
                in: sender.window,
                beforeChoosingOther: parent.beforeChoosingOther,
                onOpenWith: parent.onOpenWith
            ))
            menu.addItem(.separator())
            menu.addItem(ActionMenuItem(L("Copy File"), symbol: "doc.on.doc", handler: parent.onCopyFile))
            menu.addItem(ActionMenuItem(L("Copy Path"), symbol: "doc.on.clipboard", handler: parent.onCopyPath))
            menu.addItem(ActionMenuItem(L("Use Parent Folder as Scope"), symbol: "magnifyingglass",
                                        handler: parent.onScopeParent))
            menu.popUp(positioning: nil, at: NSPoint(x: 0, y: sender.bounds.height + 4), in: sender)
        }
    }
}
