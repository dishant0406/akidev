package live.akidev.manga.manga

import live.akidev.manga.analytics.*
import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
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

/** The one grey line under a list's name that says how the list is made. */
private fun hintFor(listId: String) = when (listId) {
    "new" -> Copy.Home.picksHintNew
    "now" -> Copy.Home.picksHintNow
    "week" -> Copy.Home.picksHintWeek
    "gems" -> Copy.Home.picksHintGems
    else -> null
}

/**
 * What people are talking about: one row of pills (Top picks, then each genre). Top picks is four lists of titles from Reddit threads and
 * Instagram reels, each in its own shape: a hero for the new ones, wide cards for what is read now, a ranked list for the week, posters for
 * the hidden gems. A genre is one ranked list. The kept copy shows at once, and a check in the background swaps in a newer one.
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
    // A genre was chosen: show its kept list and ask the network for a newer one.
    LaunchedEffect(model.genre) { model.loadGenre(app.engine) }
    val now = System.currentTimeMillis()
    val view = model.picks
    val ago = view?.generatedMs?.takeIf { it > 0 }?.let { DateUtils.getRelativeTimeSpanString(it, now, DateUtils.MINUTE_IN_MILLIS).toString() }

    // A card tapped: which list it is in, where it ranks and what kind it is, never its title.
    fun open(list: AnalyticsPickList?, picks: List<PickView>, pick: PickView) {
        if (list != null) {
            Events.pickOpened(list, picks.indexOfFirst { it == pick } + 1, AnalyticsPickKind.entries.firstOrNull { it.value == pick.kind } ?: AnalyticsPickKind.Manga)
        }
        router.push(PickRoute(pick))
    }

    AkiRefreshable({ model.load(app.engine, force = true) }, Modifier.fillMaxSize()) {
        AkiPage(narrow = false, underTabBar = false) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    AkiIconButton("back", Copy.Series.back, onClick = router::back)
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        AkiText(Copy.Home.picksTitle, AkiTextStyle.Title, isHeading = true)
                        if (ago != null) AkiText(Copy.Home.picksUpdated(ago), AkiTextStyle.Caption, tone = AkiTone.Muted)
                    }
                }
            }
            if (view == null) {
                item {
                    if (model.failed) AkiEmptyState(Copy.Home.picksEmptyTitle, Copy.Home.picksUnavailable, Modifier.heightIn(min = 320.dp), action = AkiAction(Copy.Home.picksTryAgain) { scope.launch { model.load(app.engine) } })
                    else Box(Modifier.fillMaxWidth().heightIn(min = 200.dp), contentAlignment = Alignment.Center) { AkiSpinner() }
                }
            } else {
                if (model.places.isNotEmpty()) item { GenrePills(model.places, model.genre, model::choose) }
                if (model.genre == PicksModel.TOP) {
                    val lists = model.lists(now)
                    if (lists.isEmpty()) {
                        item {
                            AkiEmptyState(Copy.Home.picksEmptyTitle, Copy.Home.picksUnavailable, Modifier.heightIn(min = 320.dp), action = AkiAction(Copy.Home.picksTryAgain) { scope.launch { model.load(app.engine, force = true) } })
                        }
                    }
                    for (list in lists) {
                        val name = AnalyticsPickList.entries.firstOrNull { it.value == list.id }
                        val open = { pick: PickView -> open(name, list.picks, pick) }
                        item(key = list.id) {
                            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                SectionHeader(list.title, hintFor(list.id))
                                when (list.id) {
                                    "new" -> Hero(list.picks, open)
                                    "now" -> WideShelf(list.picks, open)
                                    "week" -> RankedList(list.picks, open)
                                    else -> PosterShelf(list.picks, open)
                                }
                            }
                        }
                    }
                } else {
                    val list = model.genreList
                    if (list != null) {
                        // The chosen pill already names the genre, so the list has no heading of its own.
                        item(key = "genre-${list.id}") { RankedList(list.picks, { pick -> open(AnalyticsPickList.Genre, list.picks, pick) }, places = 10) }
                    } else if (model.genreFailed) {
                        item {
                            AkiEmptyState(Copy.Home.picksGenreNothing(model.genreTitle), Copy.Home.picksUnavailable, Modifier.heightIn(min = 320.dp), action = AkiAction(Copy.Home.picksTryAgain) { scope.launch { model.loadGenre(app.engine, force = true) } })
                        }
                    } else {
                        item { Box(Modifier.fillMaxWidth().heightIn(min = 200.dp), contentAlignment = Alignment.Center) { AkiSpinner() } }
                    }
                }
            }
        }
    }
}
