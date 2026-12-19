package live.akidev.manga.manga

import live.akidev.manga.analytics.*
import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import live.akidev.manga.app.LocalApp
import live.akidev.manga.app.LocalRouter
import live.akidev.manga.app.PickRoute
import live.akidev.manga.design.*
import uniffi.akimanga.PickView

/** "kind" as the person reads it. */
fun kindLabel(kind: String) = when (kind) {
    "manhwa" -> Copy.Home.picksManhwa
    "manhua" -> Copy.Home.picksManhua
    else -> Copy.Home.picksManga
}

/**
 * What people are talking about: one row of pills (the four lists, then the genres) and under it one list, in one shape: a place, a cover, a title
 * and one quiet line. The kept copy shows at once, and a check in the background swaps in a newer one. While nothing is kept yet, the yellow ring
 * of the reader turns in the middle of the screen. Nothing grey is drawn in its place.
 */
@Composable
fun PicksScreen() {
    val app = LocalApp.current
    val router = LocalRouter.current
    val scope = rememberCoroutineScope()
    val model = remember { PicksModel() }
    LaunchedEffect(Unit) {
        Events.picksOpened(AnalyticsPicksOpenFrom.SearchBar)
        model.load(app.engine)
    }
    // A pill was chosen: when it is a genre, show its kept list and ask the network for a newer one.
    LaunchedEffect(model.place) { model.loadGenre(app.engine) }
    val view = model.picks
    val list = model.current
    val ago = view?.generatedMs?.takeIf { it > 0 }?.let { DateUtils.getRelativeTimeSpanString(it, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString() }
    // Nothing to show yet and an answer on its way.
    val loading = if (view == null) !model.failed else list == null && model.isGenre && !model.genreFailed

    // A row tapped: which list it is in, where it ranks and what kind it is, never its title.
    fun open(picks: List<PickView>, pick: PickView) {
        val name = if (model.isGenre) AnalyticsPickList.Genre else AnalyticsPickList.entries.firstOrNull { it.value == model.place }
        if (name != null) {
            Events.pickOpened(name, picks.indexOfFirst { it == pick } + 1, AnalyticsPickKind.entries.firstOrNull { it.value == pick.kind } ?: AnalyticsPickKind.Manga)
        }
        router.push(PickRoute(pick))
    }

    Box(Modifier.fillMaxSize()) {
        AkiRefreshable({ model.load(app.engine, force = true) }, Modifier.fillMaxSize()) {
            AkiPage(narrow = false, underTabBar = false, spacing = 0.dp) {
                item {
                    Column(Modifier.fillMaxWidth().padding(bottom = 18.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        AkiIconButton("back", Copy.Series.back, onClick = router::back)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            AkiText(Copy.Home.picksTitle, AkiTextStyle.Title, isHeading = true)
                            if (ago != null) AkiText(Copy.Home.picksUpdated(ago), AkiTextStyle.Caption, tone = AkiTone.Muted)
                        }
                    }
                }
                if (view == null) {
                    if (model.failed) item { Empty(Copy.Home.picksEmptyTitle) { scope.launch { model.load(app.engine) } } }
                } else {
                    if (model.places.isNotEmpty()) item { Box(Modifier.padding(bottom = 14.dp)) { GenrePills(model.places, model.place, model::choose) } }
                    model.hint?.let { hint -> item { AkiText(hint, AkiTextStyle.Caption, Modifier.padding(bottom = 6.dp), tone = AkiTone.Muted) } }
                    if (list != null) {
                        itemsIndexed(list.picks, key = { _, pick -> "${list.id}-${pick.anilist}" }) { index, pick -> PickRow(index + 1, pick, divider = index > 0) { open(list.picks, it) } }
                    } else if (!loading) {
                        item {
                            if (model.isGenre) Empty(Copy.Home.picksGenreNothing(model.genreTitle)) { scope.launch { model.loadGenre(app.engine, force = true) } }
                            else Empty(Copy.Home.picksEmptyTitle) { scope.launch { model.load(app.engine, force = true) } }
                        }
                    }
                }
            }
        }
        if (loading) Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { AkiOpeningLoader(description = Copy.Ui.loading) }
    }
}

@Composable
private fun Empty(title: String, retry: () -> Unit) {
    AkiEmptyState(title, Copy.Home.picksUnavailable, Modifier.heightIn(min = 320.dp), action = AkiAction(Copy.Home.picksTryAgain, retry))
}
