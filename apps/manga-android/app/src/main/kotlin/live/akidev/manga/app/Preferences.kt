package live.akidev.manga.app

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
    var readerKind: ReaderKind? by nullableEnum("readerKind")
    var appearance by enum("appearance", Appearance.System)

    /** Sources marked 18+ are hidden until this is on. */
    var showAdult by boolean("showAdult", false)

    /** Languages to keep (empty is all). */
    var languages: List<String> by strings("languages")
    var defaultMode by enum("defaultMode", ReadingMode.Strip)

    /** Swap which screen edge goes forward. */
    var invertTaps by boolean("invertTaps", false)
    var readerBackground by enum("readerBackground", ReaderBackground.Black)
    var orientation by enum("orientation", OrientationLock.Auto)
    var autoScrollSpeed by enum("autoScrollSpeed", AutoScrollSpeed.Normal)
    var librarySort by enum("librarySort", LibrarySort.Recent)
    var libraryReversed by boolean("libraryReversed", false)

    /** What saving a series does about categories: nothing (0), ask which (-1), or put it on that category (its id). */
    var saveCategory by long("saveCategory", 0)
    var keepAwake by boolean("keepAwake", false)

    /** Anonymous usage and crash reports: on until the person turns them off. */
    var shareReports by boolean("shareReports", true)

    /** A notification when a saved series gets new chapters. */
    var notifyUpdates by boolean("notifyUpdates", false)

    /** Keep new chapters of saved series on the device without being asked. */
    var autoDownload by boolean("autoDownload", false)

    /** Auto downloads wait for Wi-Fi: on unless the person says otherwise. */
    var downloadOnWifiOnly by boolean("downloadOnWifiOnly", true)

    /** The source Discover was last on (an id, or `*` for every source). */
    var source by string("source", "")

    /** How books look: the type, the margins and the theme. Saved whole, as JSON. */
    var bookStyle: BookStyle by Stored(store, "bookStyle", BookStyle.fromJson(store.getString("bookStyle", null), tablet), { k, v -> putString(k, v.toJson()) })

    /** How the shelf of books is ordered. */
    var bookSort by enum("bookSort", BookSort.Recent)
    var bookReversed by boolean("bookReversed", false)

    /** The voice model that reads books aloud (its id); empty until one is chosen. */
    var voiceModel by string("voiceModel", "")

    /** The voice of that model that reads (its id); empty is the model's own. */
    var voiceName by string("voiceName", "")

    /** How fast a book is read aloud, as a multiple of the voice's own pace. */
    var speechRate by double("speechRate", 1.0)

    /** Turns glass off: every control is a plain tinted shape. */
    var reduceGlass by boolean("reduceGlass", false)

    /** Set by [GlassGovernor] when this phone cannot keep up with glass while a page moves. */
    var slowGlass by boolean("slowGlass", false)

    /** How one series is read: the mode the person chose for it, or null until they have. */
    fun modeOf(source: String, series: String): ReadingMode? = ReadingMode.entries.firstOrNull { it.name == store.getString("mode.$source.$series", null) }

    fun setModeOf(source: String, series: String, mode: ReadingMode) {
        store.edit { putString("mode.$source.$series", mode.name) }
    }

    // ---- how the settings are kept -----------------------------------------------------------------------------------------

    private fun boolean(key: String, default: Boolean) = Stored(store, key, store.getBoolean(key, default)) { k, v -> putBoolean(k, v) }

    private fun string(key: String, default: String) = Stored(store, key, store.getString(key, default)!!) { k, v -> putString(k, v) }

    private fun double(key: String, default: Double) = Stored(store, key, store.getFloat(key, default.toFloat()).toDouble()) { k, v -> putFloat(k, v.toFloat()) }

    private fun long(key: String, default: Long) = Stored(store, key, store.getLong(key, default)) { k, v -> putLong(k, v) }

    private fun strings(key: String) = Stored(store, key, store.getStringSet(key, emptySet())!!.sorted()) { k, v -> putStringSet(k, v.toSet()) }

    private inline fun <reified E : Enum<E>> enum(key: String, default: E) =
        Stored(store, key, enumValues<E>().firstOrNull { it.name == store.getString(key, null) } ?: default) { k, v -> putString(k, v.name) }

    private inline fun <reified E : Enum<E>> nullableEnum(key: String) =
        Stored<E?>(store, key, enumValues<E>().firstOrNull { it.name == store.getString(key, null) }) { k, v -> putString(k, v?.name) }
}

/** One stored setting: a value screens can watch, written to the phone whenever it is set. */
private class Stored<T>(
    private val store: SharedPreferences,
    private val key: String,
    first: T,
    private val write: SharedPreferences.Editor.(String, T) -> Unit,
) : ReadWriteProperty<Any?, T> {
    private var value by mutableStateOf(first)

    override fun getValue(thisRef: Any?, property: KProperty<*>) = value

    override fun setValue(thisRef: Any?, property: KProperty<*>, value: T) {
        this.value = value
        store.edit { write(key, value) }
    }
}
