import AppKit
import Sparkle

/// Updates are off for this fork unless its signed bundle explicitly configures a separate channel and key.
///
/// Findex lives in the menu bar, so an update the daily check finds doesn't pop up over whatever you're doing (Sparkle's
/// "gentle reminders"): it waits in the menu ("Update to Findex 0.6.1…"), as a dot on the menubar mark, and in the
/// window's status bar, until you open it. Checks you ask for show Sparkle's window at once.
final class Updates: NSObject, SPUUpdaterDelegate, SPUStandardUserDriverDelegate {
    private let model: AppModel
    private let policy: UpdateChannelPolicy
    private var controller: SPUStandardUpdaterController?
    /// Sparkle's window closed: the Dock icon goes unless one of Findex's windows is open.
    var onSessionEnded: () -> Void = {}

    init(model: AppModel) {
        self.model = model
        policy = UpdateChannelPolicy(info: Bundle.main.infoDictionary ?? [:])
        super.init()
    }

    var isConfigured: Bool { policy.isConfigured }

    var configurationMessage: String {
        if isConfigured {
            return L("Updates use the private channel configured for this custom build.")
        }
        if policy.requested {
            return L("Updates are disabled because this build’s update configuration is incomplete or invalid.")
        }
        return L("Updates are disabled in this custom build to protect your local changes.")
    }

    /// A debug argument can exercise a valid fork channel, but can never enable an unconfigured build.
    private var permitsSession: Bool {
        let defaults = UserDefaults.standard
        return policy.permitsSession(defaultsSuite: defaults.string(forKey: "defaultsSuite"),
                                     debugUpdates: defaults.bool(forKey: "debugUpdates"))
    }

    func start() {
        guard permitsSession, controller == nil else { return }
        let controller = SPUStandardUpdaterController(startingUpdater: false, updaterDelegate: self, userDriverDelegate: self)
        self.controller = controller
        // Sparkle otherwise prefers a previously stored SUFeedURL over this build's signed Info.plist.
        _ = controller.updater.clearFeedURLFromUserDefaults()
        controller.startUpdater()
        log("updates: \(controller.updater.automaticallyChecksForUpdates ? "checking daily" : "automatic checks off") "
            + "at \(controller.updater.feedURL?.absoluteString ?? "no feed")")
    }

    var automaticallyChecks: Bool {
        get { permitsSession && (controller?.updater.automaticallyChecksForUpdates ?? false) }
        set {
            guard permitsSession else { return }
            start()
            controller?.updater.automaticallyChecksForUpdates = newValue
        }
    }

    var canCheck: Bool { permitsSession && (controller?.updater.canCheckForUpdates ?? false) }

    /// "Check for Updates…" and the waiting update's menu item: Sparkle's window, in front.
    func checkNow() {
        guard permitsSession else { return }
        start()
        guard canCheck else { return }
        controller?.checkForUpdates(nil)
    }

    /// A check in the background, as the daily one (for `-debugUpdateCheck`).
    func checkInBackground() {
        guard permitsSession else { return }
        start()
        guard canCheck else { return }
        controller?.updater.checkForUpdatesInBackground()
    }

    func feedURLString(for updater: SPUUpdater) -> String? { policy.feedURL?.absoluteString }

    // MARK: Gentle reminders

    var supportsGentleScheduledUpdateReminders: Bool { true }

    /// An update the daily check found waits for you to open it.
    func standardUserDriverShouldHandleShowingScheduledUpdate(_ update: SUAppcastItem,
                                                             andInImmediateFocus immediateFocus: Bool) -> Bool {
        false
    }

    func standardUserDriverWillHandleShowingUpdate(_ handleShowingUpdate: Bool, forUpdate update: SUAppcastItem,
                                                   state: SPUUserUpdateState) {
        if handleShowingUpdate {
            // Sparkle's window comes up: like Findex's own windows, with the Dock icon while it's open.
            NSApp.setActivationPolicy(.regular)
            bringAppToFront()
        } else {
            model.updateAvailable = update.displayVersionString
            log("updates: \(update.displayVersionString) is available; waiting in the menu")
        }
    }

    func standardUserDriverDidReceiveUserAttention(forUpdate update: SUAppcastItem) {
        model.updateAvailable = nil
    }

    func standardUserDriverWillFinishUpdateSession() {
        model.updateAvailable = nil
        onSessionEnded()
    }

    // MARK: What happened (logged)

    func updater(_ updater: SPUUpdater, didFindValidUpdate item: SUAppcastItem) {
        log("updates: found \(item.displayVersionString) (\(item.versionString))")
    }

    func updaterDidNotFindUpdate(_ updater: SPUUpdater) {
        log("updates: up to date")
    }

    func updater(_ updater: SPUUpdater, didAbortWithError error: any Error) {
        log("updates: \(error.localizedDescription)")
    }

    func updater(_ updater: SPUUpdater, willInstallUpdate item: SUAppcastItem) {
        log("updates: installing \(item.displayVersionString)")
    }
}
