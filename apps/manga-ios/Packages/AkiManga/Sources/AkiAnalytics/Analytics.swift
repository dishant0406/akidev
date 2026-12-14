import Foundation
import PostHog

/// Usage and crash reports, through PostHog. Every call does nothing without a project token, so a local build never reports.
/// Switching reports off stops all events. Flags (news about new versions) keep working, as the SDK does by itself.
public enum Analytics {
    private static var started = false

    /// Starts the SDK. `enabled` is what the person chose in Settings, which is the one place that choice is kept.
    public static func start(enabled: Bool) {
        guard !started else { return }
        started = true
        let info = Bundle.main.infoDictionary
        guard let token = info?["PostHogToken"] as? String, !token.isEmpty else { return }
        let host = (info?["PostHogHost"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "https://us.i.posthog.com"
        let config = PostHogConfig(projectToken: token, host: host)
        // Only the events we choose to send: no automatic screens, lifecycle or taps, no replay, no profiles, no place from the address.
        config.captureScreenViews = false
        config.captureApplicationLifecycleEvents = false
        config.captureElementInteractions = false
        config.personProfiles = .never
        config.disableGeoIp = true
        config.optOut = !enabled
        PostHogSDK.shared.setup(config)
        // The SDK also keeps its own saved opt-out, and that wins at start. Settings is the truth, so make the SDK match it.
        setEnabled(enabled)
        PostHogSDK.shared.register(["app": "manga"])
        track("app_opened")
    }

    public static func track(_ name: String, _ properties: [String: Any] = [:]) {
        PostHogSDK.shared.capture(name, properties: properties)
    }

    public static func setEnabled(_ enabled: Bool) {
        if enabled { PostHogSDK.shared.optIn() } else { PostHogSDK.shared.optOut() }
    }
}
