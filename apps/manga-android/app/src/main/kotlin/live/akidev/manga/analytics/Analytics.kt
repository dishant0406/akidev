package live.akidev.manga.analytics

import android.app.Application
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.posthog.PersonProfiles
import com.posthog.PostHog
import com.posthog.PostHogBeforeSend
import com.posthog.PostHogEvent
import com.posthog.android.PostHogAndroid
import com.posthog.android.PostHogAndroidConfig
import kotlinx.coroutines.TimeoutCancellationException
import live.akidev.manga.BuildConfig
import uniffi.akimanga.MangaException
import java.io.FileNotFoundException
import java.io.IOException
import java.net.SocketTimeoutException
import java.util.concurrent.Executors

/**
 * Usage and crash reports, through PostHog. Every call does nothing without a project token, so a local build never reports.
 * Switching reports off stops all events. Flags (news about new versions) keep working, as the SDK does by itself.
 */
object Analytics {
    @Volatile private var started = false

    /** One thread does all the SDK's work, in order: setup first, then every event. The screens never wait for it. */
    private val worker = Executors.newSingleThreadExecutor { Thread(it, "aki-analytics") }

    /** The screens and sheets on show, oldest first: the last one is where the person is, for [error]. */
    private val shown = mutableListOf<String>()
    private var lastError = ""
    private var lastErrorMs = 0L

    /** Turns true when the flags have been read from PostHog (or from the copy kept from last time), so a screen can look at them again. */
    var flagsLoaded by mutableStateOf(false)
        private set

    /** Starts the SDK. [enabled] is what the person chose in Settings, which is the one place that choice is kept. */
    fun start(app: Application, enabled: Boolean) {
        if (started || BuildConfig.POSTHOG_TOKEN.isEmpty()) return
        started = true
        worker.execute { setup(app, enabled) }
    }

    private fun setup(app: Application, enabled: Boolean) {
        val config = PostHogAndroidConfig(projectToken = BuildConfig.POSTHOG_TOKEN, host = BuildConfig.POSTHOG_HOST).apply {
            // Only the events we choose to send: no automatic screens or lifecycle, no replay, no profiles, no place from the address.
            captureScreenViews = false
            captureApplicationLifecycleEvents = false
            captureDeepLinks = false
            personProfiles = PersonProfiles.NEVER
            disableGeoIp = true
            persistOptOut = false
            optOut = !enabled
            // Crashes go to PostHog error tracking by themselves, without the error message (see withoutCrashMessages).
            errorTrackingConfig.autoCapture = true
            addBeforeSend(object : PostHogBeforeSend {
                override fun run(event: PostHogEvent): PostHogEvent? =
                    if (event.event == "\$exception") event.copy(properties = event.properties?.let(::withoutCrashMessages)) else event
            })
            // Surveys are drawn by our own sheet (see SurveyHost): PostHog decides when one is due, we show it.
            surveys = true
            surveysConfig.surveysDelegate = SurveyHost
        }
        PostHogAndroid.setup(app, config)
        PostHog.register("app", "manga")
        PostHog.onFeatureFlags { flagsLoaded = true }
        Events.appOpened()
    }

    /** Sends one event. Properties are fixed values only (see docs/analytics.md): never text a person wrote. */
    fun track(name: String, properties: Map<String, Any> = emptyMap()) {
        if (started) worker.execute { PostHog.capture(name, properties = properties) }
    }

    /** A screen or sheet the person is looking at: the one send function behind `Events.screen`. PostHog draws the journey from these. */
    fun screen(name: String) {
        shown.add(name)
        if (started) worker.execute { PostHog.screen(name) }
    }

    fun leave(name: String) {
        shown.remove(name)
    }

    /** A Settings control changed. [old] is only needed for the reader kind (null means the first answer). [id] is an [AnalyticsSettingId] or an [AnalyticsReaderSetting]. */
    fun setting(id: Any, value: Any?, old: Any? = null) {
        val safe = when (value) {
            is Boolean, is Double -> value.toString()
            is Enum<*> -> value.name.lowercase()
            // Languages: how many are kept, never which.
            is List<*> -> when { value.isEmpty() -> "0"; value.size == 1 -> "1"; value.size <= 5 -> "2-5"; value.size <= 20 -> "6-20"; else -> "21+" }
            // The category saving puts a series on: none, ask, or one (never which).
            is Long -> when (value) { 0L -> "none"; -1L -> "ask"; else -> "category" }
            else -> return
        }
        when (id) {
            is AnalyticsReaderSetting -> Events.readerSettingChanged(id)
            AnalyticsSettingId.ReaderKind -> Events.readerKindChosen(AnalyticsReaderKind.valueOf((value as Enum<*>).name), firstTime = old == null)
            AnalyticsSettingId.NotifyUpdates -> Events.updateAlertsSwitched(value == true)
            is AnalyticsSettingId -> Events.settingChanged(id, safe)
        }
    }

    /** The app shows an error: the kind comes from the type of the error, never its text. At most one per screen and kind every ten seconds. */
    fun error(error: Throwable) {
        val place = shown.lastOrNull() ?: AnalyticsScreen.Home.value
        val kind = errorKind(error)
        val now = System.currentTimeMillis()
        if (lastError == "$place/$kind" && now - lastErrorMs < 10_000) return
        lastError = "$place/$kind"
        lastErrorMs = now
        Events.errorShown(place, kind)
    }

    fun errorKind(error: Throwable) = when (error) {
        is MangaException.Challenge -> AnalyticsErrorKind.Blocked
        is MangaException.Offline, is java.net.UnknownHostException -> AnalyticsErrorKind.Network
        is TimeoutCancellationException, is SocketTimeoutException -> AnalyticsErrorKind.Timeout
        is FileNotFoundException -> AnalyticsErrorKind.NotFound
        is IOException -> AnalyticsErrorKind.Storage
        else -> AnalyticsErrorKind.Other
    }

    /**
     * The JSON payload of a remote-config flag: a JSON text or an already read map, or null (no flag, flags not loaded, no token).
     * It works with reports switched off. It never sends the "flag was called" event.
     */
    fun flagPayload(key: String): Any? = if (started) PostHog.getFeatureFlagResult(key, sendFeatureFlagEvent = false)?.payload else null

    fun setEnabled(enabled: Boolean) {
        if (started) worker.execute { if (enabled) PostHog.optIn() else PostHog.optOut() }
    }
}

/**
 * A crash report keeps the error type and the place in the code, and drops the message.
 * A message can hold a source address or a file name, and the manga app never sends those.
 */
internal fun withoutCrashMessages(properties: Map<String, Any>): MutableMap<String, Any> {
    val clean = properties.toMutableMap()
    val errors = properties["\$exception_list"] as? List<*> ?: return clean
    clean["\$exception_list"] = errors.map { if (it is Map<*, *>) it.filterKeys { key -> key != "value" } else it }
    return clean
}

/** Reports the screen when it enters the composition (a sheet when it opens). */
@Composable
fun TrackScreen(screen: AnalyticsScreen) {
    DisposableEffect(screen) {
        Events.screen(screen)
        onDispose { Analytics.leave(screen.value) }
    }
}
