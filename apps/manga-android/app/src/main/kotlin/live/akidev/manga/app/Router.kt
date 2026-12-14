package live.akidev.manga.app

import live.akidev.manga.analytics.*
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Rect
import live.akidev.manga.design.AkiZoom

/** A screen pushed over the tabs. */
sealed interface Route {
    /** Whether the floating tab bar is hidden while this screen is shown. */
    val hidesTabBar: Boolean get() = true
}

/** A route on the stack. It stays on it, going out of sight, until the animation that takes it away has finished. */
class Pushed(val route: Route, val origin: Rect? = null) {
    var leaving by mutableStateOf(false)
}

/** The screens pushed over the tab the person is on: the last one is shown, going back shows the one before. Screens under it keep their state. */
class Router(private val from: () -> AnalyticsOrigin) {
    val stack = mutableStateListOf<Pushed>()

    /** The route on top, or null when the tabs are. */
    val top get() = stack.lastOrNull { !it.leaving }?.route

    fun push(route: Route, from: AnalyticsBookOpenFrom = AnalyticsBookOpenFrom.Shelf) {
        if (route is BookReaderRoute) Events.bookOpened(from, resumed = route.book.progress > 0.0)
        if (route is SeriesRoute) {
            // Where the series was opened from: the screen on top, else the tab the person is on. Never which series.
            val where = when (top) {
                is PicksRoute, is PickRoute -> AnalyticsOrigin.Picks
                is SeriesRoute -> AnalyticsOrigin.Series
                is ReaderRoute -> AnalyticsOrigin.Reader
                else -> from()
            }
            Events.seriesOpened(where)
        }
        // A series, or the picks, opened from a card or a button zooms out of it.
        stack.add(Pushed(route, if (route is SeriesRoute || route is PicksRoute || route is PickRoute) AkiZoom.take() else null))
    }

    fun back() {
        stack.lastOrNull { !it.leaving }?.leaving = true
    }

    /** Takes every pushed screen away, so the tabs show. */
    fun clear() {
        stack.forEach { it.leaving = true }
    }

    /** Called when a screen has finished leaving. */
    fun remove(pushed: Pushed) {
        stack.remove(pushed)
    }
}
