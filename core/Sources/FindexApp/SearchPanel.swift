import AppKit
import FindexKit
import Observation
import Quartz
import SwiftUI

enum SearchPhase: Equatable {
    case empty       // nothing typed
    case words       // keyword results, meaning results on the way
    case meaning     // words + meaning: final
    case wordsOnly   // final, but there's no meaning search (the model is downloading, or the encoder failed)
    case codeHint    // "code:" and nothing yet: what to type
    case codeOff     // "code:" without code folders: how to turn code search on
}

/// A compact view of the same search session as the main window, with keyboard navigation and previews.
@Observable
final class SearchPanelController {
    static let width: CGFloat = 780
    static let listWidth: CGFloat = 330
    static let fieldHeight: CGFloat = 56
    static let expandedHeight: CGFloat = 480
    static let typingPause: Duration = .milliseconds(120)
    /// It fades in and out, like Spotlight's panel.
    static let fadeIn: TimeInterval = 0.15
    static let fadeOut: TimeInterval = 0.12
    let session: SearchSession
    var query: String {
        get { session.query }
        set { session.query = newValue }
    }
    var results: [CombinedSearchResult] { session.results }
    var selection: String? { session.selection }
    var phase: SearchPhase { !isExpanded ? .empty : session.searching ? .words : .meaning }
    var isExpanded: Bool { session.files.canSearch }
    var isCode: Bool { session.search.isCode }
    var showWeaker: Bool { session.search.showWeaker }
    private(set) var note: String?
    var encoder: EngineStatus.Encoder { model.status.encoder }

    @ObservationIgnored let model: AppModel
    @ObservationIgnored private unowned let app: AppController
    @ObservationIgnored private var window: SearchPanelWindow?
    @ObservationIgnored weak var field: NSTextField?
    @ObservationIgnored private var active = false
    @ObservationIgnored private var observationGeneration = 0
    @ObservationIgnored private var finalRevision = -1
    @ObservationIgnored private var keyMonitor: Any?
    @ObservationIgnored private var mouseMonitor: Any?
    @ObservationIgnored private var resignObserver: NSObjectProtocol?
    @ObservationIgnored private var keyWindowObserver: NSObjectProtocol?
    @ObservationIgnored private var shownAt = Date.distantPast
    /// Fading out: still on screen, but gone as far as everything else is concerned.
    @ObservationIgnored private var fading = false
    /// The panel took the Dock icon away from an open window (see `show()`); it comes back once the panel is gone.
    @ObservationIgnored private var withoutDockIcon = false
    @ObservationIgnored private var activity: NSObjectProtocol?
    /// True once ↑/↓ moved the selection since the last edit: then Space previews instead of typing a space.
    private var navigated: Bool { session.navigated }
    @ObservationIgnored private var noteTask: Task<Void, Never>?
    /// Called when the final results for the current query are on screen (debug hooks use it).
    @ObservationIgnored var onFinalResults: (() -> Void)?
    /// Where ⌘C puts the file (debug runs use a private pasteboard so the real clipboard stays untouched).
    @ObservationIgnored var pasteboard = NSPasteboard.general

    init(app: AppController) {
        self.app = app
        model = app.model
        session = app.searchSession
    }

    var isVisible: Bool { window?.isVisible == true && !fading }
    var windowNumber: Int { window?.windowNumber ?? 0 }
    var isPreviewing: Bool { QLPreviewPanel.sharedPreviewPanelExists() && QLPreviewPanel.shared().isVisible }
    var rowIDs: [String] { results.map(\.id) }
    var rows: [CombinedSearchResult] { results }
    var selectedRow: CombinedSearchResult? { session.selectedResult }

    func openDiskIndex() { openInWindow() }

    // MARK: Showing

    func toggle() {
        isVisible ? hide() : show()
    }

    func show() {
        let started = Date()
        shownAt = started
        let window = self.window ?? makeWindow()
        active = true
        observationGeneration += 1
        finalRevision = -1
        session.activate(.panel)
        observeSearch()
        placeWindow(window)
        if AppController.offscreen { return }
        // With a window open the app is regular (it has the Dock icon), and a regular app's windows don't join another
        // app's fullscreen Space: the panel would stay on the desktop it was last shown on, and macOS would switch
        // there. So unless you're in one of the app's windows already, the Dock icon steps away while the panel is up.
        if NSApp.activationPolicy() == .regular, !NSApp.isActive {
            NSApp.setActivationPolicy(.accessory)
            withoutDockIcon = true
        }
        // Activate for real: a background app's main thread drops to efficiency cores (App Nap), which can make
        // search 5× slower.
        bringAppToFront()
        fading = false   // shown again while it faded out: it comes back from where it got to
        window.ignoresMouseEvents = false
        window.canHide = true
        if !window.isVisible { window.alphaValue = 0 }
        window.makeKeyAndOrderFront(nil)
        NSAnimationContext.runAnimationGroup { context in
            context.duration = Self.fadeIn
            window.animator().alphaValue = 1
        }
        if let field {
            window.makeFirstResponder(field)
            field.currentEditor()?.selectAll(nil)   // like Spotlight: the last query, selected
        }
        installKeyMonitor()
        if activity == nil {
            activity = ProcessInfo.processInfo.beginActivity(options: .userInitiatedAllowingIdleSystemSleep,
                                                             reason: "Search panel open")
        }
        let shown = Date()
        DispatchQueue.main.async {
            // The next turn of the main loop, after the window's first layout and display.
            log("panel: shown in \(ms(since: started, until: shown)), drawn by \(ms(since: started))")
        }
    }

    func hide() {
        active = false
        observationGeneration += 1
        session.deactivate(.panel)
        if QLPreviewPanel.sharedPreviewPanelExists(), QLPreviewPanel.shared().dataSource === window {
            QLPreviewPanel.shared().orderOut(nil)
        }
        removeKeyMonitor()
        PreviewPlayback.shared.stop()
        if let activity { ProcessInfo.processInfo.endActivity(activity) }
        activity = nil
        if !session.isActive {
            Thumbnails.shared.clear()
            Previews.shared.clear()
        }
        guard let window, window.isVisible, !fading else { return }
        fading = true
        window.ignoresMouseEvents = true
        NSAnimationContext.runAnimationGroup { context in
            context.duration = Self.fadeOut
            window.animator().alphaValue = 0
        } completionHandler: { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.fading else { return }   // shown again meanwhile
                self.fading = false
                window.orderOut(nil)
                window.canHide = true
                if self.withoutDockIcon {
                    self.withoutDockIcon = false
                    // Back, unless the window it stepped away for closed meanwhile.
                    if NSApp.windows.contains(where: {
                        $0 !== window && $0.level == .normal && ($0.isVisible || $0.isMiniaturized)
                    }) {
                        NSApp.setActivationPolicy(.regular)
                    }
                }
                self.app.windowClosed()
            }
        }
    }

    // MARK: Searching

    /// Observation also runs for an offscreen panel, so resize and completion follow the shared searches.
    private func observeSearch() {
        guard active else { return }
        let observedGeneration = observationGeneration
        withObservationTracking {
            _ = session.results
            _ = session.searching
            _ = session.query
            _ = session.revision
            _ = session.selection
            _ = session.files.mode
            _ = isExpanded
        } onChange: { [weak self] in
            Task { @MainActor in
                guard let self, self.active, self.observationGeneration == observedGeneration else { return }
                self.observeSearch()
            }
        }
        session.reconcileSelection()
        resizeWindow()
        if QLPreviewPanel.sharedPreviewPanelExists(), QLPreviewPanel.shared().dataSource === window { updateQuickLook() }
        guard !session.searching, isExpanded, finalRevision != session.revision else { return }
        finalRevision = session.revision
        let revision = session.revision
        DispatchQueue.main.async { [weak self] in
            guard let self, self.active, self.session.revision == revision, !self.session.searching else { return }
            self.onFinalResults?()
        }
    }

    func toggleWeaker() { session.search.showWeaker.toggle() }

    // MARK: Keys

    private func installKeyMonitor() {
        guard keyMonitor == nil else { return }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self, self.isVisible, self.owns(event) else { return event }
            return self.handle(event) ? nil : event
        }
        // A click back in the search field: Space types again (after a click on a result, it previewed).
        mouseMonitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] event in
            guard let self, let field, event.window === field.window else { return event }
            if field.bounds.contains(field.convert(event.locationInWindow, from: nil)) { session.editing() }
            return event
        }
        resignObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.didResignActiveNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.hide() }
        }
        // Another of the app's windows came forward (⌘, or ⌘N while the panel was up): the panel steps away, like
        // Spotlight, rather than float over it and take its keys.
        keyWindowObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.didBecomeKeyNotification, object: nil, queue: .main
        ) { [weak self] note in
            let window = note.object as? NSWindow
            MainActor.assumeIsolated {
                guard let self, let window, window !== self.window, !(window is QLPreviewPanel) else { return }
                if Date().timeIntervalSince(self.shownAt) < 0.5 {
                    // Activating the app can hand the key to its last window just after the panel opened: take it back.
                    self.window?.makeKey()
                } else {
                    self.hide()
                }
            }
        }
    }

    private func removeKeyMonitor() {
        for monitor in [keyMonitor, mouseMonitor].compactMap({ $0 }) { NSEvent.removeMonitor(monitor) }
        keyMonitor = nil
        mouseMonitor = nil
        for observer in [resignObserver, keyWindowObserver].compactMap({ $0 }) {
            NotificationCenter.default.removeObserver(observer)
        }
        resignObserver = nil
        keyWindowObserver = nil
    }

    /// Keys typed in the panel, or in Quick Look while the panel is the one showing it.
    private func owns(_ event: NSEvent) -> Bool {
        if event.window === window { return true }
        guard QLPreviewPanel.sharedPreviewPanelExists(), let preview = QLPreviewPanel.shared() else { return false }
        return event.window === preview && preview.dataSource === window
    }

    /// True when the key was handled here (it then doesn't reach the search field).
    private func handle(_ event: NSEvent) -> Bool {
        // An input method is composing (Japanese, Chinese…): ↩, the arrows and Esc are its keys until it's done.
        if (field?.currentEditor() as? NSTextView)?.hasMarkedText() == true { return false }
        let modifiers = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
            .subtracting([.capsLock, .numericPad, .function])
        let previewing = QLPreviewPanel.sharedPreviewPanelExists() && QLPreviewPanel.shared().isVisible
        switch event.keyCode {
        case 53:  // Esc
            if previewing { QLPreviewPanel.shared().orderOut(nil) } else { dismiss() }
            return true
        case 125, 126:  // ↓ ↑
            guard modifiers.isEmpty else { return false }
            moveSelection(by: event.keyCode == 125 ? 1 : -1)
            return true
        case 36, 76:  // ↩, enter
            if modifiers == .command {
                revealSelected()
            } else if modifiers.isEmpty {
                openSelected()
            } else {
                return false
            }
            return true
        case 49 where modifiers.isEmpty && (navigated || previewing) && selection != nil:  // Space
            toggleQuickLook()
            return true
        case 16 where modifiers == .command:  // ⌘Y
            toggleQuickLook()
            return true
        case 31 where modifiers == .command:  // ⌘O: the same search in the window, for a bigger look
            openInWindow()
            return true
        case 8 where modifiers == .command:
            // ⌘C copies the selected file, except right after you selected some of the query text (the panel opens
            // with the last query selected, and arrowing to a result means you want the file).
            let textSelected = (field?.currentEditor()?.selectedRange.length ?? 0) > 0
            if textSelected, !navigated { return false }
            copySelected()
            return true
        default:
            return false
        }
    }

    func moveSelection(by step: Int) {
        session.move(by: step)
        if QLPreviewPanel.sharedPreviewPanelExists(), QLPreviewPanel.shared().dataSource === window { updateQuickLook() }
    }

    func select(_ row: CombinedSearchResult) { session.select(row) }

    // MARK: Actions

    /// ↩: the file in its app, at the page or moment that matched when the app can be told where.
    func openSelected() {
        guard let row = selectedRow else { return }
        session.open(row)
        hide()
    }

    func openSelected(withApplicationAt appURL: URL) {
        guard let row = selectedRow else { return }
        session.open(row, withApplicationAt: appURL)
        hide()
    }

    func revealSelected() {
        guard let row = selectedRow else { return }
        session.reveal(row)
        hide()
    }

    func copySelected() {
        guard let row = selectedRow else { return }
        // As a file, like ⌘C in Finder: paste into a folder, a chat or a mail.
        session.copy(row, to: pasteboard)
        flash(L("Copied \(row.name)"))
    }

    /// Acquire the main window before releasing the panel so the query, filters, pages and selection stay intact.
    func openInWindow() {
        app.showSearchWindow()
        hide()
    }

    /// No folders yet: hide, and open where they're chosen.
    func chooseFolders() {
        hide()
        app.chooseFolders()
    }

    /// "code:" without code search: hide, and open where code folders are chosen.
    func setUpCodeSearch() {
        hide()
        app.chooseCodeFolders()
    }

    /// An example from the code hint, as if typed.
    func tryExample(_ text: String) {
        query = text
    }

    /// Esc: hide, and give the keyboard back to the app you came from (at once: the fade doesn't hold it).
    private func dismiss() {
        // Hiding the app gives the keyboard back at once; the panel is left out of it so that it can still fade. So are
        // the app's windows: brought back by the panel's next activation, they'd take macOS to their Space.
        window?.canHide = false
        let windows = NSApp.windows.filter { $0 !== window && $0.canHide && $0.isVisible }
        windows.forEach { $0.canHide = false }
        hide()
        NSApp.hide(nil)
        windows.forEach { $0.canHide = true }
    }

    private func flash(_ text: String) {
        note = text
        noteTask?.cancel()
        noteTask = Task {
            try? await Task.sleep(for: .seconds(1.6))
            guard !Task.isCancelled else { return }
            note = nil
        }
    }

    // MARK: Quick Look

    func toggleQuickLook() {
        let panel = QLPreviewPanel.shared()!
        if QLPreviewPanel.sharedPreviewPanelExists(), panel.isVisible {
            panel.orderOut(nil)
        } else if selectedRow != nil {
            session.recordRecentSearch()
            updateQuickLook()
            panel.makeKeyAndOrderFront(nil)
        }
    }

    /// Quick Look shows the selected result at its page or moment.
    private func updateQuickLook() {
        window?.previewURL = selectedRow?.url
        QLPreviewPanel.shared().reloadData()
        QuickLookMoment.show(selectedRow?.semantic, in: QLPreviewPanel.shared())
    }

    // MARK: Window

    private func makeWindow() -> SearchPanelWindow {
        let window = SearchPanelWindow()
        let hosting = NSHostingView(rootView: SearchPanelView(controller: self))
        hosting.sizingOptions = []
        window.contentView = Self.background(containing: hosting)
        self.window = window
        return window
    }

    private var desiredHeight: CGFloat {
        isExpanded ? Self.expandedHeight : Self.fieldHeight
    }

    /// Centered on the screen with the pointer, a little above the middle, like Spotlight.
    private func placeWindow(_ window: NSWindow) {
        let screen = NSScreen.screens.first { NSMouseInRect(NSEvent.mouseLocation, $0.frame, false) } ?? NSScreen.main
        let area = screen?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let top = area.maxY - area.height * 0.16
        let height = desiredHeight
        window.setFrame(NSRect(x: area.midX - Self.width / 2, y: top - height, width: Self.width, height: height),
                        display: true)
    }

    /// Grows or shrinks downward, keeping the search field where it is.
    private func resizeWindow() {
        guard let window else { return }
        let height = desiredHeight
        guard abs(window.frame.height - height) > 0.5 else { return }
        // Not in the middle of a SwiftUI update: resizing from inside one sizes the view wrong.
        DispatchQueue.main.async {
            var frame = window.frame
            frame.origin.y += frame.height - height
            frame.size.height = height
            window.setFrame(frame, display: true)
        }
    }

    /// Glass (or vibrancy before macOS 26) behind the SwiftUI content. The content sits beside the glass rather than
    /// inside it, since NSGlassEffectView resizes its contentView itself.
    private static func background(containing content: NSView) -> NSView {
        let radius: CGFloat = 18
        let backdrop: NSView
        if #available(macOS 26.0, *) {
            let glass = NSGlassEffectView()
            glass.cornerRadius = radius
            backdrop = glass
        } else {
            let effect = NSVisualEffectView()
            effect.material = .popover
            effect.state = .active
            effect.blendingMode = .behindWindow
            effect.wantsLayer = true
            effect.layer?.cornerRadius = radius
            effect.layer?.masksToBounds = true
            backdrop = effect
        }
        let container = NSView()
        for view in [backdrop, content] {
            view.frame = container.bounds
            view.autoresizingMask = [.width, .height]
            container.addSubview(view)
        }
        return container
    }

    /// Draws the panel into a PNG (see `Snapshot`); the glass doesn't draw that way, so it's on the window color.
    func snapshot(to url: URL) throws {
        try Snapshot.write(window, to: url, cornerRadius: 18)
    }
}

/// The floating panel. Unlike most floating panels it becomes key, because you type into it.
final class SearchPanelWindow: NSPanel, QLPreviewPanelDataSource {
    /// What Space / ⌘Y previews.
    var previewURL: URL?

    init() {
        super.init(contentRect: NSRect(x: 0, y: 0, width: SearchPanelController.width,
                                       height: SearchPanelController.fieldHeight),
                   styleMask: [.borderless, .fullSizeContentView], backing: .buffered, defer: true)
        isFloatingPanel = true
        level = .floating
        hidesOnDeactivate = false   // the controller hides it, and also tidies up
        collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        isReleasedWhenClosed = false
        animationBehavior = .none
    }

    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }

    // Quick Look asks the responder chain who controls it; the panel does. (These come from a nonisolated NSObject
    // category; Quick Look calls them on the main thread.)
    nonisolated override func acceptsPreviewPanelControl(_ panel: QLPreviewPanel!) -> Bool { true }

    nonisolated override func beginPreviewPanelControl(_ panel: QLPreviewPanel!) {
        MainActor.assumeIsolated {
            panel.dataSource = self
            // Above the floating search panel.
            panel.level = NSWindow.Level(rawValue: level.rawValue + 1)
        }
    }

    nonisolated override func endPreviewPanelControl(_ panel: QLPreviewPanel!) {
        MainActor.assumeIsolated {
            panel.dataSource = nil
        }
    }

    func numberOfPreviewItems(in panel: QLPreviewPanel!) -> Int {
        previewURL == nil ? 0 : 1
    }

    func previewPanel(_ panel: QLPreviewPanel!, previewItemAt index: Int) -> (any QLPreviewItem)! {
        previewURL as NSURL?
    }
}
