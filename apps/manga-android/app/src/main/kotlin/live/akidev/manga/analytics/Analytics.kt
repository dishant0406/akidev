package live.akidev.manga.analytics

import android.app.Application
import com.posthog.PersonProfiles
import com.posthog.PostHog
import com.posthog.android.PostHogAndroid
import com.posthog.android.PostHogAndroidConfig
import live.akidev.manga.BuildConfig

/**
 * Usage and crash reports, through PostHog. Every call does nothing without a project token, so a local build never reports.
 * Switching reports off stops all events. Flags (news about new versions) keep working, as the SDK does by itself.
 */
object Analytics {
    private var started = false

    /** Starts the SDK. [enabled] is what the person chose in Settings, which is the one place that choice is kept. */
    fun start(app: Application, enabled: Boolean) {
        if (started || BuildConfig.POSTHOG_TOKEN.isEmpty()) return
        started = true
        val config = PostHogAndroidConfig(projectToken = BuildConfig.POSTHOG_TOKEN, host = BuildConfig.POSTHOG_HOST).apply {
            // Only the events we choose to send: no automatic screens or lifecycle, no replay, no profiles, no place from the address.
            captureScreenViews = false
            captureApplicationLifecycleEvents = false
            captureDeepLinks = false
            personProfiles = PersonProfiles.NEVER
            disableGeoIp = true
            persistOptOut = false
            optOut = !enabled
        }
        PostHogAndroid.setup(app, config)
        PostHog.register("app", "manga")
        track("app_opened")
    }

    fun track(name: String, properties: Map<String, Any> = emptyMap()) = PostHog.capture(name, properties = properties)

    fun setEnabled(enabled: Boolean) = if (enabled) PostHog.optIn() else PostHog.optOut()
}
