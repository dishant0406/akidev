package live.akidev.manga.whatsnew

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import live.akidev.manga.BuildConfig
import live.akidev.manga.analytics.Analytics
import live.akidev.manga.app.Preferences
import org.json.JSONObject
import java.time.LocalDate

/** Where the update button goes: the Google Play page of this app. The Play app opens through `market://`; a phone without it gets the web page. */
object AppLinks {
    const val PLAY_APP = "market://details?id=live.akidev.manga"
    const val PLAY_PAGE = "https://play.google.com/store/apps/details?id=live.akidev.manga"
}

/** The small label on an item's title line. */
enum class WhatsNewTag { New, Improved, Fixed }

/** [icon] is the name of one of the app's own icons (see [ICONS]), never anything the payload drew. */
class WhatsNewItem(val title: String, val body: String, val icon: String = DEFAULT_ICON, val tag: WhatsNewTag? = null)

private const val DEFAULT_ICON = "sparkles"

/** The names the payload may use for `icon`, and the icon each one draws. An unknown name draws [DEFAULT_ICON]. */
private val ICONS = mapOf(
    "bolt" to "bolt", "book" to "book", "bell" to "bell", "sparkle" to "sparkles", "search" to "search", "download" to "download",
    "heart" to "heart", "globe" to "globe", "shield" to "shield", "gear" to "settings", "play" to "play", "star" to "star",
)

/** One block of the payload: a title and a short list. */
class WhatsNewContent(val title: String, val items: List<WhatsNewItem>)

/** What the sheet should do now. */
sealed interface WhatsNewDecision {
    data object None : WhatsNewDecision
    class New(val content: WhatsNewContent, val version: String) : WhatsNewDecision
    class Missing(val content: WhatsNewContent, val version: String) : WhatsNewDecision
}

private const val MAX_ITEMS = 8
private const val MAX_TITLE = 80
private const val MAX_BODY = 300
private val VERSION = Regex("""\d+(\.\d+)*""")

/** "1.12" as [1, 12], or null when it is not digits and dots. */
private fun parts(version: String?) = version?.trim()?.takeIf { VERSION.matches(it) }?.split(".")?.map { it.toIntOrNull() ?: Int.MAX_VALUE }

/** Compares versions part by part as numbers (1.9 is lower than 1.12; 1.12 equals 1.12.0). */
fun compareVersions(a: List<Int>, b: List<Int>): Int {
    for (i in 0 until maxOf(a.size, b.size)) {
        val order = a.getOrElse(i) { 0 }.compareTo(b.getOrElse(i) { 0 })
        if (order != 0) return order
    }
    return 0
}

private fun content(json: JSONObject?): WhatsNewContent? {
    json ?: return null
    val title = json.optString("title").trim().take(MAX_TITLE)
    if (title.isEmpty()) return null
    val list = json.optJSONArray("items")
    val items = (0 until (list?.length() ?: 0)).mapNotNull { i ->
        val item = list?.optJSONObject(i) ?: return@mapNotNull null
        val name = item.optString("title").trim().take(MAX_TITLE)
        if (name.isEmpty()) null else WhatsNewItem(
            name, item.optString("body").trim().take(MAX_BODY), ICONS[item.optString("icon").trim().lowercase()] ?: DEFAULT_ICON,
            WhatsNewTag.entries.firstOrNull { it.name.lowercase() == item.optString("tag").trim().lowercase() },
        )
    }.take(MAX_ITEMS)
    return WhatsNewContent(title, items)
}

/**
 * What to show for the flag's payload (JSON text, or a map the SDK already read). [lastSeen] is the version whose "new" sheet was shown last,
 * [lastMissingDay] the day (yyyy-MM-dd) the "missing" sheet was shown last. Anything unreadable is [WhatsNewDecision.None]: it never throws.
 * The store version equal to this app is "new" (once per version); higher than this app is "missing" (once per day); lower is a beta, so nothing.
 */
fun decideWhatsNew(payload: Any?, appVersion: String, lastSeen: String?, lastMissingDay: String?, today: String): WhatsNewDecision {
    val json = try {
        when (payload) {
            is JSONObject -> payload
            is Map<*, *> -> JSONObject(payload)
            is String -> JSONObject(payload)
            else -> return WhatsNewDecision.None
        }
    } catch (_: Exception) {
        return WhatsNewDecision.None
    }
    val version = json.optString("version").trim()
    val store = parts(version) ?: return WhatsNewDecision.None
    val app = parts(appVersion) ?: return WhatsNewDecision.None
    val order = compareVersions(store, app)
    return when {
        order == 0 -> {
            val seen = parts(lastSeen)
            if (seen != null && compareVersions(seen, store) == 0) return WhatsNewDecision.None
            content(json.optJSONObject("new"))?.let { WhatsNewDecision.New(it, version) } ?: WhatsNewDecision.None
        }
        order > 0 -> {
            if (lastMissingDay == today) return WhatsNewDecision.None
            content(json.optJSONObject("missing"))?.let { WhatsNewDecision.Missing(it, version) } ?: WhatsNewDecision.None
        }
        else -> WhatsNewDecision.None
    }
}

/** The version to store as seen on the first start of a new install (nothing stored, onboarding not done), so a new person never sees "new". Null: store nothing. */
fun firstStartVersion(lastSeen: String?, onboardingDone: Boolean, appVersion: String): String? =
    if (lastSeen.isNullOrEmpty() && !onboardingDone) appVersion else null

/** The What's New sheet: [showing] is what is on the screen now (null: nothing). */
class WhatsNewModel(private val prefs: Preferences) {
    var showing by mutableStateOf<WhatsNewDecision?>(null)
        private set

    /** True once the first look has been made, so a survey knows it is not about to be pushed aside. */
    var settled by mutableStateOf(false)

    /** Call once the first screen is up, after Preferences know whether onboarding is done. */
    fun firstStart() {
        firstStartVersion(prefs.whatsNewSeen, prefs.readerKind != null, BuildConfig.VERSION_NAME)?.let { prefs.whatsNewSeen = it }
    }

    /** Reads the flag and, if the rules say so, puts the sheet up and remembers it was shown. Call only when no other sheet or screen is over the tabs. */
    fun check() {
        if (showing != null) return
        val today = LocalDate.now().toString()
        val decision = decideWhatsNew(Analytics.flagPayload("whats-new-android"), BuildConfig.VERSION_NAME, prefs.whatsNewSeen, prefs.whatsNewMissingDay, today)
        when (decision) {
            is WhatsNewDecision.New -> prefs.whatsNewSeen = decision.version
            is WhatsNewDecision.Missing -> prefs.whatsNewMissingDay = today
            WhatsNewDecision.None -> return
        }
        showing = decision
    }

    fun close() {
        showing = null
    }
}
