import AppKit
import UniformTypeIdentifiers

struct OpenWithApp: Identifiable, Equatable {
    let url: URL
    let bundleIdentifier: String?
    let name: String
    let version: String?
    let isDefault: Bool
    let disambiguated: Bool

    var id: String { url.path }

    var displayTitle: String {
        if disambiguated, let version, !version.isEmpty {
            return "\(name) (\(version))"
        }
        return name
    }
}

enum OpenWith {
    private static let editorBundleIDs = [
        "com.apple.TextEdit",
        "dev.zed.Zed",
        "dev.zed.Zed-Preview",
        "com.todesktop.230313mzl4w4u92",
        "com.microsoft.VSCode",
        "com.microsoft.VSCodeInsiders",
        "com.exafunction.windsurf",
        "com.vscodium",
        "com.sublimetext.4",
        "com.sublimetext.3",
        "com.jetbrains.intellij",
        "com.jetbrains.intellij.ce",
        "com.jetbrains.pycharm",
        "com.jetbrains.pycharm.ce",
        "com.jetbrains.WebStorm",
        "com.jetbrains.CLion",
        "com.jetbrains.goland",
        "com.jetbrains.rustrover",
        "com.jetbrains.PhpStorm",
        "com.jetbrains.rubymine",
        "com.google.android.studio",
        "com.apple.dt.Xcode",
        "com.barebones.bbedit",
        "com.macromates.TextMate",
    ]

    struct AppMetadata {
        let canonical: URL
        let bundleIdentifier: String?
        let name: String
        let version: String?
    }

    static func applications(for fileURL: URL) -> [OpenWithApp] {
        let workspace = NSWorkspace.shared
        let defaultApp = workspace.urlForApplication(toOpen: fileURL)
        let candidates = workspace.urlsForApplications(toOpen: fileURL)
        let supplemental = supplementalApplications(for: fileURL, workspace: workspace)
        return arrange(
            defaultApp: defaultApp,
            candidates: candidates,
            supplemental: supplemental,
            excludedBundleID: Bundle.main.bundleIdentifier,
            excludedURL: Bundle.main.bundleURL,
            metadata: systemMetadata(for:)
        )
    }

    static func arrange(
        defaultApp: URL?,
        candidates: [URL],
        supplemental: [URL] = [],
        excludedBundleID: String? = nil,
        excludedURL: URL? = nil,
        metadata: (URL) -> AppMetadata
    ) -> [OpenWithApp] {
        struct Entry {
            let meta: AppMetadata
            let isDefault: Bool
        }

        let excludedCanonical = excludedURL.map { metadata($0).canonical.path }
        var seenPaths = Set<String>()
        var seenBundles = Set<String>()
        var defaultEntry: Entry?
        var otherEntries: [Entry] = []

        func accept(_ rawURL: URL, isDefault: Bool) {
            let meta = metadata(rawURL)
            if let excludedCanonical, meta.canonical.path == excludedCanonical { return }
            if let excludedBundleID, !excludedBundleID.isEmpty, meta.bundleIdentifier == excludedBundleID { return }
            guard seenPaths.insert(meta.canonical.path).inserted else { return }
            if let bundleID = meta.bundleIdentifier, !bundleID.isEmpty {
                let key = "\(bundleID)|\(meta.version ?? "")"
                guard seenBundles.insert(key).inserted else { return }
            }
            let entry = Entry(meta: meta, isDefault: isDefault)
            if isDefault, defaultEntry == nil {
                defaultEntry = entry
            } else {
                otherEntries.append(entry)
            }
        }

        if let defaultApp {
            accept(defaultApp, isDefault: true)
        }
        for url in candidates {
            accept(url, isDefault: false)
        }
        for url in supplemental {
            accept(url, isDefault: false)
        }

        otherEntries.sort { a, b in
            let cmp = a.meta.name.localizedStandardCompare(b.meta.name)
            if cmp != .orderedSame { return cmp == .orderedAscending }
            let vCmp = (a.meta.version ?? "").localizedStandardCompare(b.meta.version ?? "")
            if vCmp != .orderedSame { return vCmp == .orderedAscending }
            return a.meta.canonical.path < b.meta.canonical.path
        }

        let allEntries = (defaultEntry.map { [$0] } ?? []) + otherEntries
        var nameCounts: [String: Int] = [:]
        for entry in allEntries {
            nameCounts[entry.meta.name, default: 0] += 1
        }

        return allEntries.map { entry in
            OpenWithApp(
                url: entry.meta.canonical,
                bundleIdentifier: entry.meta.bundleIdentifier,
                name: entry.meta.name,
                version: entry.meta.version,
                isDefault: entry.isDefault,
                disambiguated: (nameCounts[entry.meta.name] ?? 0) > 1
            )
        }
    }

    private static func systemMetadata(for url: URL) -> AppMetadata {
        let canonical = url.resolvingSymlinksInPath().standardizedFileURL
        let bundle = Bundle(url: canonical)
        let rawName = FileManager.default.displayName(atPath: canonical.path)
        let trimmedName: String
        if rawName.lowercased().hasSuffix(".app"), rawName.count > 4 {
            trimmedName = String(rawName.dropLast(4))
        } else if !rawName.isEmpty {
            trimmedName = rawName
        } else {
            trimmedName = canonical.deletingPathExtension().lastPathComponent
        }
        let version = bundle?.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String
        return AppMetadata(
            canonical: canonical,
            bundleIdentifier: bundle?.bundleIdentifier,
            name: trimmedName,
            version: version
        )
    }

    private static func supplementalApplications(for fileURL: URL, workspace: NSWorkspace) -> [URL] {
        var isDirectory: ObjCBool = false
        let exists = FileManager.default.fileExists(atPath: fileURL.path, isDirectory: &isDirectory)
        if exists && isDirectory.boolValue {
            return editorBundleIDs
                .filter { $0 != "com.apple.TextEdit" }
                .compactMap { workspace.urlForApplication(withBundleIdentifier: $0) }
        }
        guard isTextOrConfigLike(fileURL) else { return [] }
        return editorBundleIDs.compactMap { workspace.urlForApplication(withBundleIdentifier: $0) }
    }

    static func isTextOrConfigLike(_ fileURL: URL) -> Bool {
        let ext = fileURL.pathExtension
        guard !ext.isEmpty else { return true }
        guard let utType = UTType(filenameExtension: ext) else { return true }
        if !utType.isDeclared { return true }
        let textTypes: [UTType] = [.text, .sourceCode, .xml, .json, .yaml, .propertyList, .script]
        return textTypes.contains { utType.conforms(to: $0) }
    }

    static func icon(for appURL: URL) -> NSImage {
        let base = NSWorkspace.shared.icon(forFile: appURL.path)
        let copy = (base.copy() as? NSImage) ?? base
        copy.size = NSSize(width: 16, height: 16)
        return copy
    }

    private static let setVisibilitySelector = NSSelectorFromString("setPreferredImageVisibility:")

    static func setVisibleImage(_ image: NSImage?, on item: NSMenuItem) {
        item.image = image
        guard image != nil, item.responds(to: setVisibilitySelector) else { return }
        // macOS 27 hides NSMenuItem images by default unless preferredImageVisibility == .visible (1).
        item.setValue(1, forKey: "preferredImageVisibility")
    }

    static func setSymbol(_ systemName: String, on item: NSMenuItem) {
        setVisibleImage(NSImage(systemSymbolName: systemName, accessibilityDescription: nil), on: item)
    }

    static func menuItem(
        for fileURL: URL,
        in window: NSWindow?,
        beforeChoosingOther: (() -> Void)? = nil,
        onOpenWith: @escaping (URL) -> Void
    ) -> NSMenuItem {
        let item = NSMenuItem(title: L("Open With"), action: nil, keyEquivalent: "")
        setSymbol("arrow.up.forward.app", on: item)
        let submenu = NSMenu(title: L("Open With"))
        let controller = OpenWithSubmenuController(
            fileURL: fileURL,
            window: window,
            beforeChoosingOther: beforeChoosingOther,
            onOpenWith: onOpenWith
        )
        submenu.delegate = controller
        item.submenu = submenu
        item.representedObject = controller
        return item
    }

    static func chooseApplication(
        for fileURL: URL,
        in window: NSWindow?,
        beforePresenting: (() -> Void)? = nil,
        onChoose: @escaping (URL) -> Void
    ) {
        let panel = NSOpenPanel()
        panel.directoryURL = URL(fileURLWithPath: "/Applications", isDirectory: true)
        panel.allowedContentTypes = [.application]
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.treatsFilePackagesAsDirectories = false
        panel.prompt = L("Open")
        panel.message = L("Choose an application to open “\(fileURL.lastPathComponent)”.")
        if let window, window.isVisible, window.level == .normal {
            panel.beginSheetModal(for: window) { response in
                if response == .OK, let url = panel.url { onChoose(url) }
            }
        } else {
            beforePresenting?()
            NSApp.activate(ignoringOtherApps: true)
            panel.begin { response in
                if response == .OK, let url = panel.url { onChoose(url) }
            }
        }
    }
}

private final class OpenWithItemTarget: NSObject {
    let handler: () -> Void
    init(_ handler: @escaping () -> Void) { self.handler = handler }
    @objc func invoke() { handler() }
}

private final class OpenWithSubmenuController: NSObject, NSMenuDelegate {
    let fileURL: URL
    weak var window: NSWindow?
    let beforeChoosingOther: (() -> Void)?
    let onOpenWith: (URL) -> Void

    init(fileURL: URL, window: NSWindow?, beforeChoosingOther: (() -> Void)?, onOpenWith: @escaping (URL) -> Void) {
        self.fileURL = fileURL
        self.window = window
        self.beforeChoosingOther = beforeChoosingOther
        self.onOpenWith = onOpenWith
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        let apps = OpenWith.applications(for: fileURL)
        if let first = apps.first, first.isDefault {
            menu.addItem(appItem(first, title: L("\(first.displayTitle) (default)")))
            menu.addItem(.separator())
            for app in apps.dropFirst() {
                menu.addItem(appItem(app, title: app.displayTitle))
            }
        } else {
            for app in apps {
                menu.addItem(appItem(app, title: app.displayTitle))
            }
        }
        if !apps.isEmpty {
            menu.addItem(.separator())
        }
        let otherItem = actionItem(L("Other…")) { [fileURL, weak window, beforeChoosingOther, onOpenWith] in
            OpenWith.chooseApplication(
                for: fileURL,
                in: window,
                beforePresenting: beforeChoosingOther,
                onChoose: onOpenWith
            )
        }
        OpenWith.setSymbol("ellipsis.circle", on: otherItem)
        menu.addItem(otherItem)
    }

    private func appItem(_ app: OpenWithApp, title: String) -> NSMenuItem {
        let item = actionItem(title) { [onOpenWith, url = app.url] in onOpenWith(url) }
        OpenWith.setVisibleImage(OpenWith.icon(for: app.url), on: item)
        return item
    }

    private func actionItem(_ title: String, handler: @escaping () -> Void) -> NSMenuItem {
        let target = OpenWithItemTarget(handler)
        let item = NSMenuItem(title: title, action: #selector(OpenWithItemTarget.invoke), keyEquivalent: "")
        item.target = target
        item.representedObject = target
        return item
    }
}
