import Foundation

/// A bundle opts into its own Sparkle update channel via Info.plist. User defaults can never opt a build in.
nonisolated struct UpdateChannelPolicy {
    static let enabledKey = "FindexUpdatesEnabled"

    let requested: Bool
    let feedURL: URL?
    var isConfigured: Bool { feedURL != nil }

    init(info: [String: Any]) {
        requested = info[Self.enabledKey] as? Bool == true
        guard requested,
              let bundleID = info["CFBundleIdentifier"] as? String, !bundleID.isEmpty,
              bundleID == bundleID.trimmingCharacters(in: .whitespacesAndNewlines),
              let key = info["SUPublicEDKey"] as? String,
              let bytes = Data(base64Encoded: key), bytes.count == 32,
              bytes.base64EncodedString() == key,
              let feed = info["SUFeedURL"] as? String,
              !feed.unicodeScalars.contains(where: CharacterSet.whitespacesAndNewlines.union(.controlCharacters).contains),
              let components = URLComponents(string: feed), components.scheme?.lowercased() == "https",
              let host = components.host?.lowercased(), !host.isEmpty,
              components.user == nil, components.password == nil, components.fragment == nil,
              components.port.map({ (0...65_535).contains($0) }) ?? true,
              let url = components.url else {
            feedURL = nil
            return
        }
        feedURL = url
    }

    func permitsSession(defaultsSuite: String?, debugUpdates: Bool) -> Bool {
        isConfigured && (defaultsSuite == nil || debugUpdates)
    }
}
