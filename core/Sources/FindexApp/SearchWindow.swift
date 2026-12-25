import AppKit
import FindexKit
import Observation
import Quartz
import SwiftUI

/// One query and one result list for meaning, names and content, with shared type filters and previews.
/// Closing the window releases its views; searches continue if the floating panel is still open.
@Observable
final class SearchWindowController: NSObject, NSWindowDelegate {
    let session: SearchSession
    var search: SearchModel { session.search }
    var files: DiskIndexModel { session.files }
    var kindFilter: CombinedResultKind? {
        get { session.kindFilter }
        set { session.kindFilter = newValue }
    }
    var sourceFilter: SearchMatchSource? {
        get { session.sourceFilter }
        set { session.sourceFilter = newValue }
    }
    var selection: String? {
        get { session.selection }
        set { session.selection = newValue }
    }
    var showsPreview = true
    var showsFilters = false
    var navigated: Bool { session.navigated }
    @ObservationIgnored private unowned let app: AppController
    @ObservationIgnored private var window: QuickLookWindow?
    @ObservationIgnored private var keyMonitor: Any?
    @ObservationIgnored private var mouseMonitor: Any?

    init(app: AppController) {
        self.app = app
        session = app.searchSession
    }

    var isVisible: Bool { window?.isVisible == true }
    var fileMode: DiskIndexMode? { files.mode }
    var isFileSearch: Bool { files.mode != .automatic && files.mode != .meaning }
    var allResults: [CombinedSearchResult] { session.allResults }
    var results: [CombinedSearchResult] { session.results }
    var selectedResult: CombinedSearchResult? { session.selectedResult }
    var searching: Bool { session.searching }
    var recentSearches: [String] { session.displayedRecentSearches }

    var windowNumber: Int { window?.windowNumber ?? 0 }
    var searchFieldIdentifier: ObjectIdentifier? { search.field.map(ObjectIdentifier.init) }
    var query: String {
        get { session.query }
        set { session.query = newValue }
    }

    func show(query: String? = nil, kind: ResultGroupKind? = nil) {
        let window = self.window ?? makeWindow()
        if let query {
            setMode(.automatic)
            kindFilter = kind.map { CombinedResultKind($0) }
            self.query = query
        }
        search.filter = nil
        session.activate(.window)
        present(window)
    }

    func showFiles(query: String? = nil) {
        let window = self.window ?? makeWindow()
        if let query { setMode(.automatic); self.query = query }
        session.activate(.window)
        present(window)
    }

    /// Advanced searches are optional. Automatic searches meaning, names and content together.
    func setMode(_ mode: DiskIndexMode?) {
        let mode = mode ?? .automatic
        guard mode != files.mode else { return }
        let cursor = (search.field?.currentEditor() as? NSTextView)?.selectedRange()
        session.setMode(mode)
        if QLPreviewPanel.sharedPreviewPanelExists(), QLPreviewPanel.shared().dataSource === window {
            QLPreviewPanel.shared().orderOut(nil)
        }
        PreviewPlayback.shared.stop()
        if !showsFilters { focusSearch(selectAll: false) }
        if let cursor, let editor = search.field?.currentEditor() as? NSTextView, !editor.hasMarkedText() {
            let count = query.utf16.count
            let location = min(cursor.location, count)
            editor.setSelectedRange(NSRange(location: location, length: min(cursor.length, count - location)))
        }
    }

    func select(_ row: CombinedSearchResult) { session.select(row) }
    func move(by delta: Int) { session.move(by: delta) }
    func editing() { session.editing() }
    func open(_ row: CombinedSearchResult) { session.open(row) }
    func open(_ row: CombinedSearchResult, withApplicationAt appURL: URL) {
        session.open(row, withApplicationAt: appURL)
    }
    func reveal(_ row: CombinedSearchResult) { session.reveal(row) }
    func copy(_ row: CombinedSearchResult, pathOnly: Bool = false) { session.copy(row, pathOnly: pathOnly) }
    func removeRecentSearch(_ text: String) { session.removeRecentSearch(text) }
    func clearRecentSearches() { session.clearRecentSearches() }

    func refresh() { session.refresh() }

    private func present(_ window: QuickLookWindow) {
        app.present(window)
        if !AppController.offscreen { window.makeFirstResponder(search.field) }
        installKeyMonitor()
    }

    func close() { window?.close() }

    private func makeWindow() -> QuickLookWindow {
        let window = QuickLookWindow(contentRect: NSRect(x: 0, y: 0, width: 1040, height: 700),
                                     styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                                     backing: .buffered, defer: false)
        window.toolbar = NSToolbar(identifier: "FindexSearch")
        window.toolbarStyle = .unified
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.title = "Findex"
        window.minSize = NSSize(width: 820, height: 520)
        window.isReleasedWhenClosed = false
        window.delegate = self
        if UserDefaults.standard.string(forKey: "defaultsSuite") == nil {
            window.setFrameAutosaveName("FindexSearchWindow")
        }
        window.contentView = NSHostingView(rootView: SearchWindowView(controller: self, search: search, files: files,
                                                                     model: app.model, app: app))
        if window.frame.origin == .zero { window.center() }
        self.window = window
        return window
    }

    func windowWillClose(_ notification: Notification) {
        if QLPreviewPanel.sharedPreviewPanelExists(), QLPreviewPanel.shared().dataSource === window {
            QLPreviewPanel.shared().orderOut(nil)
        }
        removeKeyMonitor()
        session.deactivate(.window)
        PreviewPlayback.shared.stop()
        window?.contentView = nil
        window = nil
        app.windowClosed()
    }

    func snapshot(to url: URL) throws { try Snapshot.write(window, to: url) }

    func chooseScope() {
        guard let window else { return }
        let picker = NSOpenPanel()
        picker.canChooseDirectories = true
        picker.canChooseFiles = false
        picker.allowsMultipleSelection = false
        picker.prompt = L("Search Here")
        picker.message = L("Limit these results to a folder. DiskIndex keeps its own whole-disk index.")
        picker.beginSheetModal(for: window) { [weak self] response in
            if response == .OK, let url = picker.url { self?.files.filters.scope = url.path }
        }
    }

    func chooseNear() {
        guard let window else { return }
        let picker = NSOpenPanel()
        picker.canChooseDirectories = false
        picker.canChooseFiles = true
        picker.allowsMultipleSelection = false
        picker.prompt = L("Prefer Nearby Files")
        picker.beginSheetModal(for: window) { [weak self] response in
            if response == .OK, let url = picker.url { self?.files.filters.near = url.path }
        }
    }

    func focusSearch(selectAll: Bool = true) {
        guard !AppController.offscreen else { return }
        window?.makeFirstResponder(search.field)
        if selectAll { search.field?.currentEditor()?.selectAll(nil) }
        editing()
    }

    // MARK: Keys

    private func installKeyMonitor() {
        guard keyMonitor == nil else { return }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self, let window else { return event }
            let previewing = QLPreviewPanel.sharedPreviewPanelExists() && QLPreviewPanel.shared().isVisible
                && event.window === QLPreviewPanel.shared() && QLPreviewPanel.shared().dataSource === window
            guard event.window === window || previewing else { return event }
            return handle(event) ? nil : event
        }
        mouseMonitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] event in
            guard let self, let window, event.window === window, let field = search.field else { return event }
            if field.bounds.contains(field.convert(event.locationInWindow, from: nil)) {
                editing()
            }
            return event
        }
    }

    private func removeKeyMonitor() {
        for monitor in [keyMonitor, mouseMonitor].compactMap({ $0 }) { NSEvent.removeMonitor(monitor) }
        keyMonitor = nil
        mouseMonitor = nil
    }

    private func handle(_ event: NSEvent) -> Bool {
        if (window?.firstResponder as? NSTextView)?.hasMarkedText() == true { return false }
        let modifiers = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
            .subtracting([.capsLock, .numericPad, .function])
        if event.keyCode == 3, modifiers == .command { focusSearch(); return true }
        if event.keyCode == 15, modifiers == .command { refresh(); return true }
        if let editor = window?.firstResponder as? NSTextView,
           editor !== search.field?.currentEditor() { return false }
        let previewing = QLPreviewPanel.sharedPreviewPanelExists() && QLPreviewPanel.shared().isVisible
        switch event.keyCode {
        case 125, 126:
            guard modifiers.isEmpty else { return false }
            move(by: event.keyCode == 125 ? 1 : -1)
        case 36, 76:
            guard let row = selectedResult else { return false }
            if modifiers == .command { reveal(row) }
            else if modifiers.isEmpty { open(row) }
            else { return false }
        case 49 where modifiers.isEmpty && (navigated || previewing) && selectedResult != nil:
            toggleQuickLook()
        case 16 where modifiers == .command:
            toggleQuickLook()
        case 18...23 where modifiers == .command:
            let kinds: [CombinedResultKind?] = [nil, .screenshots, .images, .documents, .video, .audio]
            let index = [18, 19, 20, 21, 23, 22].firstIndex(of: Int(event.keyCode)) ?? 0
            kindFilter = kinds[index]
        case 26 where modifiers == .command:
            kindFilter = .code
        case 8 where modifiers == [.command, .option]:
            guard let row = selectedResult else { return false }
            copy(row, pathOnly: true)
        case 8 where modifiers == .command && navigated:
            guard let row = selectedResult else { return false }
            copy(row)
        case 53 where modifiers.isEmpty:
            if previewing { QLPreviewPanel.shared().orderOut(nil) }
            else if !query.isEmpty { query = "" }
            else { return false }
        default: return false
        }
        updateQuickLook()
        return true
    }

    func toggleQuickLook() {
        let panel = QLPreviewPanel.shared()!
        if panel.isVisible, panel.dataSource === window { panel.orderOut(nil) }
        else if selectedResult != nil {
            session.recordRecentSearch()
            updateQuickLook(force: true)
            panel.makeKeyAndOrderFront(nil)
        }
    }

    func updateQuickLook(force: Bool = false) {
        guard force || (QLPreviewPanel.sharedPreviewPanelExists() && QLPreviewPanel.shared().isVisible
                        && QLPreviewPanel.shared().dataSource === window) else { return }
        window?.previewURL = selectedResult?.url
        QLPreviewPanel.shared().reloadData()
        QuickLookMoment.show(selectedResult?.semantic, in: QLPreviewPanel.shared())
    }

}

private extension CombinedResultKind {
    init(_ kind: ResultGroupKind) {
        switch kind {
        case .screenshots: self = .screenshots
        case .images: self = .images
        case .documents: self = .documents
        case .video: self = .video
        case .audio: self = .audio
        case .code: self = .code
        }
    }
}

/// A window that hands Quick Look the selected file (Space / ⌘Y).
final class QuickLookWindow: NSWindow, QLPreviewPanelDataSource {
    var previewURL: URL?

    nonisolated override func acceptsPreviewPanelControl(_ panel: QLPreviewPanel!) -> Bool { true }

    nonisolated override func beginPreviewPanelControl(_ panel: QLPreviewPanel!) {
        MainActor.assumeIsolated { panel.dataSource = self }
    }

    nonisolated override func endPreviewPanelControl(_ panel: QLPreviewPanel!) {
        MainActor.assumeIsolated { panel.dataSource = nil }
    }

    func numberOfPreviewItems(in panel: QLPreviewPanel!) -> Int {
        previewURL == nil ? 0 : 1
    }

    func previewPanel(_ panel: QLPreviewPanel!, previewItemAt index: Int) -> (any QLPreviewItem)! {
        previewURL as NSURL?
    }
}

// MARK: Views

struct SearchWindowView: View {
    @Bindable var controller: SearchWindowController
    @Bindable var search: SearchModel
    @Bindable var files: DiskIndexModel
    let model: AppModel
    let app: AppController
    @State private var fieldFocused = false

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            CombinedResultsView(controller: controller, model: model, app: app)
            Divider()
            statusBar
        }
        .ignoresSafeArea(.container, edges: .top)
        .frame(minWidth: 820, minHeight: 520)
        .onChange(of: controller.selection) { _, _ in controller.updateQuickLook() }
        .task(id: controller.results.map(\.id)) {
            // List can report its new rows from an NSTableView delegate callback; select on the next turn.
            await Task.yield()
            guard !Task.isCancelled else { return }
            controller.session.reconcileSelection()
        }
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                HStack(spacing: 9) {
                    Image(systemName: "magnifyingglass")
                        .font(.system(size: 17, weight: .semibold)).foregroundStyle(Brand.gradient).frame(width: 22)
                    SearchField(text: $controller.query, fontSize: 18, placeholder: placeholder,
                                onMake: { search.field = $0 }, onFocus: {
                                    fieldFocused = $0
                                    if $0 { controller.editing() }
                                })
                    if !controller.query.isEmpty {
                        Button { controller.query = "" } label: {
                            Image(systemName: "xmark.circle.fill").foregroundStyle(.tertiary)
                        }.buttonStyle(.plain).help(L("Clear"))
                    }
                }
                .padding(.horizontal, 12).frame(height: 38)
                .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(Color.primary.opacity(0.06)))
                .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .strokeBorder(Color.accentColor.opacity(fieldFocused ? 0.6 : 0), lineWidth: 2))
                .animation(.easeOut(duration: 0.15), value: fieldFocused)
                Button { controller.showsPreview.toggle() } label: {
                    Image(systemName: "sidebar.right").font(.system(size: 15))
                        .foregroundStyle(controller.showsPreview ? AnyShapeStyle(Color.accentColor) : AnyShapeStyle(.secondary))
                }.buttonStyle(.plain).help(controller.showsPreview ? L("Hide Preview") : L("Show Preview"))
                Button { app.showSettings() } label: {
                    Image(systemName: "gearshape").font(.system(size: 15)).foregroundStyle(.secondary)
                }.buttonStyle(.plain).help(L("Settings (⌘,)"))
            }
            .padding(.leading, 78).frame(height: 52)
            HStack(spacing: 10) {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 6) {
                        kindChip(nil)
                        ForEach(CombinedResultKind.allCases) { kind in kindChip(kind) }
                    }.fixedSize()
                    HStack(spacing: 6) {
                        kindChip(nil)
                        ForEach(Array(CombinedResultKind.allCases.prefix(5))) { kind in kindChip(kind) }
                        extraKindsMenu
                    }.fixedSize()
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if let source = controller.sourceFilter {
                    activeSourceChip(source)
                }
                let hasActiveOptions = files.mode != .automatic || files.filters != DiskIndexFilters()
                Button { controller.showsFilters.toggle() } label: {
                    Label(files.mode == .automatic ? L("Filters") : L("\(files.mode.title) · Filters"),
                          systemImage: hasActiveOptions ? "line.3.horizontal.decrease.circle.fill" : "line.3.horizontal.decrease")
                }
                .controlSize(.small)
                .popover(isPresented: $controller.showsFilters) {
                    SearchOptionsView(controller: controller, search: files)
                }
            }
        }
        .padding(.horizontal, 14).padding(.bottom, 10)
    }

    private func kindChip(_ kind: CombinedResultKind?) -> some View {
        let selected = controller.kindFilter == kind
        return Button { controller.kindFilter = selected ? nil : kind } label: {
            HStack(spacing: 5) {
                if let kind { Image(systemName: kind.symbol).font(.system(size: 10.5)) }
                Text(kind?.title ?? L("All"))
            }
            .font(.system(size: 12, weight: .medium))
            .foregroundStyle(selected ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
            .padding(.horizontal, 10).padding(.vertical, 4)
            .background(Capsule().fill(selected ? AnyShapeStyle(Color.accentColor)
                                                : AnyShapeStyle(Color.primary.opacity(0.06))))
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private var extraKindsMenu: some View {
        let kinds = Array(CombinedResultKind.allCases.dropFirst(5))
        let selected = controller.kindFilter.flatMap { kinds.contains($0) ? $0 : nil }
        return Menu {
            ForEach(kinds) { kind in
                Button { controller.kindFilter = selected == kind ? nil : kind } label: {
                    Label(kind.title, systemImage: selected == kind ? "checkmark" : kind.symbol)
                }
            }
        } label: {
            Text(selected?.title ?? L("More"))
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(selected == nil ? Color.primary : Color.accentColor)
        }
        .menuStyle(.borderlessButton).fixedSize()
        .help(L("More file types"))
    }

    private func activeSourceChip(_ source: SearchMatchSource) -> some View {
        Button { controller.sourceFilter = nil } label: {
            HStack(spacing: 4) {
                Image(systemName: source.symbol).font(.system(size: 10))
                Text(source.title)
                Image(systemName: "xmark.circle.fill").font(.system(size: 10.5)).opacity(0.8)
            }
            .font(.system(size: 11.5, weight: .medium))
            .foregroundStyle(Color.accentColor)
            .padding(.horizontal, 8).padding(.vertical, 3.5)
            .background(Capsule().fill(Color.accentColor.opacity(0.14)))
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .help(L("Clear"))
    }

    private var placeholder: String {
        files.mode == .automatic ? L("Search a name, words in a file, or describe what you remember…") : files.mode.placeholder
    }

    private var statusBar: some View {
        HStack(spacing: 10) {
            if controller.searching { ProgressView().controlSize(.mini) }
            Text(statusText).lineLimit(1)
            Spacer(minLength: 0)
            if !model.download.isReady, !controller.query.isEmpty, (files.mode == .automatic || files.mode == .meaning) {
                Text(L("Meaning search unavailable")).foregroundStyle(.tertiary).help(model.meaningUnavailable ?? "")
            }
            Button { files.refreshStatus(); files.showsStatus = true } label: {
                Label(L("Index Status"), systemImage: "internaldrive")
            }
            .buttonStyle(.plain)
            .popover(isPresented: $files.showsStatus) {
                VStack(alignment: .leading, spacing: 0) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Findex").font(.headline)
                        Text(model.statusLine).font(.system(size: 12)).foregroundStyle(.secondary)
                        Button(L("Choose Folders…")) { files.showsStatus = false; app.chooseFolders() }
                    }.padding(20)
                    Divider()
                    DiskIndexIndexStatusView(search: files)
                }
            }
        }
        .font(.system(size: 11)).foregroundStyle(.secondary)
        .padding(.horizontal, 14).frame(height: 28)
    }

    private var statusText: String {
        if controller.query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
           (files.mode == .automatic || files.mode == .meaning) {
            return L("Names, text and meaning — one search")
        }
        let count = controller.results.count
        return (count == 1 ? L("1 file") : L("\(count.formatted()) files"))
            + (controller.searching ? L(" · searching…") : "")
            + (files.partial ? L(" · partial results") : "")
            + (files.contentPending > 0 ? L(" · text is still indexing") : "")
    }
}
