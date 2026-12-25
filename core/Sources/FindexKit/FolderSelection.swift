import Foundation

/// Which folders Findex searches: the folders you chose, minus the folders you skipped inside them. A skip applies
/// inside the chosen folders that contain it, and a chosen folder is searched whole even inside a skipped one (skip
/// Downloads/Media, still choose Downloads/Media/Courses). The crawler, the search filter and the folder lists in
/// onboarding and Settings all follow this rule.
///
/// The folder lists show folders with one level of their subfolders, each with a checkbox. A subfolder can be searched
/// without the rest of its folder (it's chosen on its own), or left out of a folder that's searched (it's skipped).
/// A folder the walk never enters from above (hidden, `.noindex`, a developer folder) isn't searched by the folder
/// holding it, so choosing it on its own keeps it (`reaches`).
public struct FolderSelection: Equatable, Sendable {
    /// A folder's checkbox: all of it, some of its subfolders, or none.
    public enum Mark: Sendable {
        case on, mixed, off
    }

    public private(set) var chosen: [String]
    public private(set) var skipped: [String]
    /// Folders already searched (when Settings adds more): whatever is clicked, they stay.
    public let kept: [String]

    public init(chosen: [String] = [], skipped: [String] = [], kept: [String] = []) {
        self.chosen = Self.unique(chosen)
        self.skipped = Self.unique(skipped)
        self.kept = Self.unique(kept)
    }

    /// Whether `path` (a folder or a file) is searched.
    public func isSearched(_ path: String) -> Bool {
        Self.isSearched(path, folders: kept + chosen, skipped: skipped)
    }

    public static func isSearched(_ path: String, folders: [String], skipped: [String]) -> Bool {
        folders.contains { folder in
            (samePath(path, folder) || reaches(path, from: folder))
                && !skipped.contains { skip in isInside(skip, folder) && (samePath(path, skip) || isInside(path, skip)) }
        }
    }

    /// Whether a walk of `folder` gets to `path`: inside it, with no hidden, `.noindex` or developer folder on the way.
    /// The crawl never enters those from above (`Rules.isWalked`); chosen on their own they're read whole.
    public static func reaches(_ path: String, from folder: String) -> Bool {
        guard isInside(path, folder) else { return false }
        #if os(Windows)
        let pParts = canonicalSlashes(path).split(separator: "/")
        let fParts = canonicalSlashes(folder).split(separator: "/")
        return !pParts.dropFirst(fParts.count).contains { part in
            let lower = part.lowercased()
            return lower.hasPrefix(".") || lower.hasSuffix(".noindex")
                || Rules.skippedFolderNames.contains { $0.lowercased() == lower }
        }
        #else
        let rest = path.dropFirst(folder.hasSuffix("/") ? folder.count : folder.count + 1)
        return !rest.split(separator: "/").contains {
            $0.hasPrefix(".") || $0.hasSuffix(".noindex") || Rules.skippedFolderNames.contains(String($0))
        }
        #endif
    }

    /// The closest chosen (or kept) folder that searches `path`.
    public func searchedAs(_ path: String) -> String? {
        (kept + chosen).filter { folder in
            (Self.samePath(path, folder) || Self.isInside(path, folder)) && Self.isSearched(path, folders: [folder], skipped: skipped)
        }.max { $0.count < $1.count }
    }

    /// What the indexer gets: kept and chosen folders, without those another one already searches whole.
    public var folders: [String] {
        let all = Self.unique(kept + chosen)
        return all.filter { folder in
            !all.contains { other in
                !Self.samePath(other, folder) && Self.isInside(folder, other)
                    && Self.isSearched(folder, folders: [other], skipped: skipped)
            }
        }
    }

    /// The skips that leave something out (inside a folder that's searched).
    public var effectiveSkips: [String] {
        let folders = self.folders
        return skipped.filter { skip in folders.contains { Self.isInside(skip, $0) } }
    }

    /// A folder's checkbox: mixed when some of its subfolders are skipped (it's searched) or chosen (it isn't).
    /// Deeper choices don't show here; the folder lists name them.
    public func mark(_ folder: String) -> Mark {
        if isSearched(folder) {
            return skipped.contains { Self.samePath(Self.parent($0), folder) && !isSearched($0) } ? .mixed : .on
        }
        return (kept + chosen).contains { Self.samePath(Self.parent($0), folder) } ? .mixed : .off
    }

    /// Checks or unchecks a folder and its subfolders: all of it, or none of it.
    public mutating func setFolder(_ folder: String, on: Bool) {
        skipped.removeAll { Self.samePath(Self.parent($0), folder) }
        chosen.removeAll { Self.samePath(Self.parent($0), folder) }
        setSubfolder(folder, on: on)
    }

    /// Checks or unchecks one folder, leaving the choices inside it as they are.
    public mutating func setSubfolder(_ folder: String, on: Bool) {
        if on {
            skipped.removeAll { Self.samePath($0, folder) }
            if !isSearched(folder) { chosen.append(folder) }
        } else {
            chosen.removeAll { Self.samePath($0, folder) }
            if isSearched(folder) { skipped.append(folder) }
        }
    }

    /// Stops skipping `folder` (without choosing it).
    public mutating func unskip(_ folder: String) {
        skipped.removeAll { Self.samePath($0, folder) }
    }

    private static func canonicalSlashes(_ path: String) -> String {
        #if os(Windows)
        var s = path.replacingOccurrences(of: "\\", with: "/")
        while s.count > 1 && s.hasSuffix("/") { s.removeLast() }
        return s
        #else
        return path
        #endif
    }

    static func samePath(_ a: String, _ b: String) -> Bool {
        #if os(Windows)
        return canonicalSlashes(a).lowercased() == canonicalSlashes(b).lowercased()
        #else
        return a == b
        #endif
    }

    public static func isInside(_ path: String, _ folder: String) -> Bool {
        #if os(Windows)
        let p = canonicalSlashes(path).lowercased()
        let f = canonicalSlashes(folder).lowercased()
        let prefix = f.hasSuffix("/") ? f : f + "/"
        return p.count > prefix.count && p.hasPrefix(prefix)
        #else
        return path.hasPrefix(folder.hasSuffix("/") ? folder : folder + "/")
        #endif
    }

    public static func parent(_ path: String) -> String {
        (canonicalSlashes(path) as NSString).deletingLastPathComponent
    }

    /// The path as a walk of the folder reports it (/private/var where `standardizedFileURL` says /var).
    public static func realPath(_ path: String) -> String {
        #if os(Windows)
        return URL(fileURLWithPath: path).resolvingSymlinksInPath().path
        #else
        guard let real = realpath(path, nil) else { return path }
        defer { free(real) }
        return String(cString: real)
        #endif
    }

    private static func unique(_ paths: [String]) -> [String] {
        var seen = Set<String>()
        return paths.filter {
            #if os(Windows)
            let key = canonicalSlashes($0).lowercased()
            #else
            let key = $0
            #endif
            return seen.insert(key).inserted
        }
    }
}
