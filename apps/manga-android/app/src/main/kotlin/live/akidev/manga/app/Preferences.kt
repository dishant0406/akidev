package live.akidev.manga.app

import live.akidev.manga.analytics.*
import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import live.akidev.manga.books.BookSort
import live.akidev.manga.design.Copy
import live.akidev.manga.books.BookStyle
import androidx.core.content.edit
import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty

enum class Appearance(val title: String) {
    System(Copy.Settings.AppearanceName.system), Light(Copy.Settings.AppearanceName.light), Dark(Copy.Settings.AppearanceName.dark)
}

/** What the person mostly reads. Everything is always there; this only decides what comes first. */
enum class ReaderKind(val title: String) { Manga(Copy.Settings.mangaAndComics), Books(Copy.Home.books) }

enum class ReadingMode(val title: String, val shortTitle: String) {
    Strip(Copy.Reader.modeLongStrip, Copy.Reader.modeStrip), Paged(Copy.Reader.modePagedLeftToRight, Copy.Reader.modePaged),
    RightToLeft(Copy.Reader.modePagedRightToLeft, Copy.Reader.modeRightToLeft)
}

enum class ReaderBackground(val title: String) {
    Black(Copy.Settings.ReaderBackgroundName.black), Grey(Copy.Settings.ReaderBackgroundName.darkGrey)
}

enum class OrientationLock(val title: String) {
    Auto(Copy.Settings.OrientationName.auto), Portrait(Copy.Settings.OrientationName.portrait), Landscape(Copy.Settings.OrientationName.landscape)
}

/** How fast the strip scrolls by itself, in dp a second. */
enum class AutoScrollSpeed(val title: String, val dpPerSecond: Float) {
    Slow(Copy.Settings.ScrollSpeedName.slow, 45f), Normal(Copy.Settings.ScrollSpeedName.normal, 90f),
    Fast(Copy.Settings.ScrollSpeedName.fast, 170f), Rapid(Copy.Settings.ScrollSpeedName.rapid, 300f)
}

enum class LibrarySort(val title: String) {
    Recent(Copy.Books.SortName.recent), Added(Copy.Books.SortName.added), Title(Copy.Books.SortName.title), Unread(Copy.Home.unread),
    Chapters(Copy.Settings.sortTotalChapters), Latest(Copy.Settings.sortLatestChapter), Random(Copy.Settings.sortRandom)
}

/**
 * What the person chose in Settings, kept so it survives launches. Each setting is one line: its name, and what it is until the person
 * says otherwise. Reading one in a screen makes the screen update when it changes.
 */
class Preferences(context: Context) {
    private val store = context.getSharedPreferences("aki", Context.MODE_PRIVATE)

    /** A tablet's page is bigger and read from further, so its text starts larger. */
    private val tablet = context.resources.configuration.smallestScreenWidthDp >= 600

    /** Null until the person has said (a fresh install asks). */
    var readerKind: ReaderKind? by nullableEnum("readerKind", AnalyticsSettingId.ReaderKind)
    var appearance by enum("appearance", Appearance.System, AnalyticsSettingId.Appearance)

    /** Sources marked 18+ are hidden until this is on. */
    var showAdult by boolean("showAdult", false, AnalyticsSettingId.ShowAdult)

    /** Languages to keep (empty is all). */
    var languages: List<String> by strings("languages", AnalyticsSettingId.LanguagesSet)
    var defaultMode by enum("defaultMode", ReadingMode.Strip, AnalyticsSettingId.DefaultMode)

    /** Swap which screen edge goes forward. */
    var invertTaps by boolean("invertTaps", false, AnalyticsReaderSetting.InvertTaps)
    var readerBackground by enum("readerBackground", ReaderBackground.Black, AnalyticsReaderSetting.Background)
    var orientation by enum("orientation", OrientationLock.Auto, AnalyticsReaderSetting.Orientation)
    var autoScrollSpeed by enum("autoScrollSpeed", AutoScrollSpeed.Normal, AnalyticsReaderSetting.AutoScrollSpeed)
    var librarySort by enum("librarySort", LibrarySort.Recent, AnalyticsSettingId.LibrarySort)
    var libraryReversed by boolean("libraryReversed", false)

    /** What saving a series does about categories: nothing (0), ask which (-1), or put it on that category (its id). */
    var saveCategory by long("saveCategory", 0, AnalyticsSettingId.SaveCategory)
    var keepAwake by boolean("keepAwake", false, AnalyticsReaderSetting.KeepAwake)

    /** Anonymous usage and crash reports: on until the person turns them off. */
    var shareReports by boolean("shareReports", true)

    /** The version whose "What's new" sheet was shown last (empty: none yet), and the day the "you are missing out" sheet was shown last (yyyy-MM-dd). */
    var whatsNewSeen by string("whatsNewSeen", "")
    var whatsNewMissingDay by string("whatsNewMissingDay", "")

    /** A notification when a saved series gets new chapters. */
    var notifyUpdates by boolean("notifyUpdates", false, AnalyticsSettingId.NotifyUpdates)

    /** Keep new chapters of saved series on the device without being asked. */
    var autoDownload by boolean("autoDownload", false, AnalyticsSettingId.AutoDownload)

    /** Auto downloads wait for Wi-Fi: on unless the person says otherwise. */
    var downloadOnWifiOnly by boolean("downloadOnWifiOnly", true, AnalyticsSettingId.WifiOnly)

    /** The source Discover was last on (an id, or `*` for every source). */
    var source by string("source", "")

    /** How books look: the type, the margins and the theme. Saved whole, as JSON. */
    var bookStyle: BookStyle by Stored(store, "bookStyle", BookStyle.fromJson(store.getString("bookStyle", null), tablet), null, { k, v -> putString(k, v.toJson()) })

    /** How the shelf of books is ordered. */
    var bookSort by enum("bookSort", BookSort.Recent, AnalyticsSettingId.BookSort)
    var bookReversed by boolean("bookReversed", false)

    /** The voice model that reads books aloud (its id); empty until one is chosen. */
    var voiceModel by string("voiceModel", "")

    /** The voice of that model that reads (its id); empty is the model's own. */
    var voiceName by string("voiceName", "")

    /** How fast a book is read aloud, as a multiple of the voice's own pace. */
    var speechRate by double("speechRate", 1.0, AnalyticsSettingId.SpeechRate)

    /** Turns glass off: every control is a plain tinted shape. */
    var reduceGlass by boolean("reduceGlass", false, AnalyticsSettingId.Glass)

    /** Set by [GlassGovernor] when this phone cannot keep up with glass while a page moves. */
    var slowGlass by boolean("slowGlass", false)

    /** How one series is read: the mode the person chose for it, or null until they have. */
    fun modeOf(source: String, series: String): ReadingMode? = ReadingMode.entries.firstOrNull { it.name == store.getString("mode.$source.$series", null) }

    fun setModeOf(source: String, series: String, mode: ReadingMode) {
        store.edit { putString("mode.$source.$series", mode.name) }
    }

    // ---- how the settings are kept -----------------------------------------------------------------------------------------

    private fun boolean(key: String, default: Boolean, report: Any? = null) = Stored(store, key, store.getBoolean(key, default), report) { k, v -> putBoolean(k, v) }

    private fun string(key: String, default: String) = Stored(store, key, store.getString(key, default)!!, null) { k, v -> putString(k, v) }

    private fun double(key: String, default: Double, report: Any? = null) = Stored(store, key, store.getFloat(key, default.toFloat()).toDouble(), report) { k, v -> putFloat(k, v.toFloat()) }

    private fun long(key: String, default: Long, report: Any? = null) = Stored(store, key, store.getLong(key, default), report) { k, v -> putLong(k, v) }

    private fun strings(key: String, report: Any? = null) = Stored(store, key, store.getStringSet(key, emptySet())!!.sorted(), report) { k, v -> putStringSet(k, v.toSet()) }

    private inline fun <reified E : Enum<E>> enum(key: String, default: E, report: Any? = null) =
        Stored(store, key, enumValues<E>().firstOrNull { it.name == store.getString(key, null) } ?: default, report) { k, v -> putString(k, v.name) }

    private inline fun <reified E : Enum<E>> nullableEnum(key: String, report: Any? = null) =
        Stored<E?>(store, key, enumValues<E>().firstOrNull { it.name == store.getString(key, null) }, report) { k, v -> putString(k, v?.name) }
}

/** One stored setting: a value screens can watch, written to the phone whenever it is set. A [report] id (an `AnalyticsSettingId` or `AnalyticsReaderSetting`) also reports the change. */
private class Stored<T>(
    private val store: SharedPreferences,
    private val key: String,
    first: T,
    private val report: Any?,
    private val write: SharedPreferences.Editor.(String, T) -> Unit,
) : ReadWriteProperty<Any?, T> {
    private var value by mutableStateOf(first)

    override fun getValue(thisRef: Any?, property: KProperty<*>) = value

    override fun setValue(thisRef: Any?, property: KProperty<*>, value: T) {
        val old = this.value
        this.value = value
        store.edit { write(key, value) }
        if (report != null && value != old) Analytics.setting(report, value, old)
    }
}
