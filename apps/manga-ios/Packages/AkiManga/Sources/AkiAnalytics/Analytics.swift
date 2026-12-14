import Foundation
import PostHog
import SwiftUI

/// Usage and crash reports, through PostHog. Every call does nothing without a project token, so a local build never reports.
/// Switching reports off stops all events. Flags (news about new versions) keep working, as the SDK does by itself.
public enum Analytics {
    private static var started = false
    /// Every call into the SDK goes through this one queue, in order. Setting the SDK up takes about 20 ms, which the first screen must not wait for.
    private static let queue = DispatchQueue(label: "live.akidev.analytics", qos: .utility)

    /// Starts the SDK. `enabled` is what the person chose in Settings, which is the one place that choice is kept.
    public static func start(enabled: Bool) {
        guard !started else { return }
        started = true
        let info = Bundle.main.infoDictionary
        guard let token = info?["PostHogToken"] as? String, !token.isEmpty else { return }
        let host = (info?["PostHogHost"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "https://us.i.posthog.com"
        queue.async {
            let config = PostHogConfig(projectToken: token, host: host)
            // Only the events we choose to send: no automatic screens, lifecycle or taps, no replay, no profiles, no place from the address.
            config.captureScreenViews = false
            config.captureApplicationLifecycleEvents = false
            config.captureElementInteractions = false
            config.personProfiles = .never
            config.disableGeoIp = true
            config.optOut = !enabled
            // Surveys are drawn by the app (see Surveys.swift), not by the SDK.
            config.surveysConfig.surveysDelegate = SurveyDelegate()
            PostHogSDK.shared.setup(config)
            // The SDK also keeps its own saved opt-out, and that wins at start. Settings is the truth, so make the SDK match it.
            if enabled { PostHogSDK.shared.optIn() } else { PostHogSDK.shared.optOut() }
            PostHogSDK.shared.register(["app": "manga"])
            Events.appOpened()
        }
    }

    public static func track(_ name: String, _ properties: [String: Any] = [:]) {
        queue.async { PostHogSDK.shared.capture(name, properties: properties) }
    }

    /// The screen or sheet showing now, and the last two full screens (sheets do not count), to tell where an action started.
    public nonisolated(unsafe) private(set) static var current = ""
    nonisolated(unsafe) private static var base = ""
    nonisolated(unsafe) private static var before = ""
    /// Where the series page showing now was opened from (the catalog's `from`).
    public nonisolated(unsafe) private(set) static var seriesFrom = AnalyticsOrigin.other

    /// A screen or sheet the person is looking at. PostHog draws the journey from these.
    public static func screen(_ name: String) {
        current = name
        if !name.hasSuffix("_sheet"), !name.hasPrefix("book_sheet_"), name != base { before = base; base = name }
        queue.async { PostHogSDK.shared.screen(name) }
    }

    /// Where the series page that just opened came from: the full screen under it. Also kept for the reader.
    public static func seriesOpened() {
        switch before {
        case "home", "welcome": seriesFrom = .home  // The welcome card is part of Home.
        case "library": seriesFrom = .library
        case "updates": seriesFrom = .updates
        case "history": seriesFrom = .history
        case "picks", "pick_detail": seriesFrom = .picks
        case "global_search": seriesFrom = .search
        default: seriesFrom = .other
        }
        Events.seriesOpened(from: seriesFrom)
    }

    /// `0`, `1`, `2-5`, `6-20` or `21+`: how many, without the exact number.
    public static func countBucket(_ count: Int) -> String {
        switch count {
        case ...0: "0"
        case 1: "1"
        case 2...5: "2-5"
        case 6...20: "6-20"
        default: "21+"
        }
    }

    /// The JSON of a remote-config flag, or nil when there is none. Reading it sends no event, and it works while reports are off.
    public static func flagPayload(_ key: String) -> Any? {
        PostHogSDK.shared.getFeatureFlagResult(key, sendFeatureFlagEvent: false)?.payload
    }

    /// Runs `body` on the main thread each time the flags load (the saved ones at start, then the fresh ones).
    public static func onFlags(_ body: @escaping () -> Void) {
        queue.async { PostHogSDK.shared.onFeatureFlags { _ in body() } }
    }

    /// The app sets this to take surveys. A survey that comes before it is set waits and is handed over then.
    public nonisolated(unsafe) static var surveyHandler: ((SurveyRun) -> Void)? {
        didSet { if let run = waitingSurvey, let surveyHandler { waitingSurvey = nil; surveyHandler(run) } }
    }
    nonisolated(unsafe) private static var waitingSurvey: SurveyRun?

    static func deliver(_ run: SurveyRun) {
        if let surveyHandler { surveyHandler(run) } else { waitingSurvey = run }
    }

    public static func setEnabled(_ enabled: Bool) {
        queue.async { if enabled { PostHogSDK.shared.optIn() } else { PostHogSDK.shared.optOut() } }
    }
}

public extension View {
    /// Reports the screen when it shows (and again each time the person comes back to it).
    func analyticsScreen(_ screen: AnalyticsScreen) -> some View {
        onAppear { Events.screen(screen) }
    }
}
