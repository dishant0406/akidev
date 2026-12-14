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
 * What people are talking about: four lists of titles from Reddit threads and Instagram reels, a pill per kind of series, and a different
 * shape for each list: a hero for the new ones, wide cards for what is read now, a ranked list for the week, posters for the hidden gems.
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
    val now = System.currentTimeMillis()
    val view = model.picks
    val ago = view?.generatedMs?.takeIf { it > 0 }?.let { DateUtils.getRelativeTimeSpanString(it, now, DateUtils.MINUTE_IN_MILLIS).toString() }

    AkiRefreshable({ model.load(app.engine, force = true) }, Modifier.fillMaxSize()) {
        AkiPage(narrow = false, underTabBar = false) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    AkiIconButton("back", Copy.Series.back, onClick = router::back)
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        AkiText(Copy.Home.picksTitle, AkiTextStyle.Title, isHeading = true)
                        if (ago != null) AkiText("${Copy.Home.picksUpdated(ago)} · ${Copy.Home.picksFromWhere}", AkiTextStyle.Caption, tone = AkiTone.Muted)
                        if (view?.offline == true) AkiText(Copy.Home.picksOffline, AkiTextStyle.Caption, tone = AkiTone.Muted)
                    }
                }
            }
            if (view == null) {
                item {
                    if (model.failed) AkiEmptyState(Copy.Home.picksEmptyTitle, Copy.Home.picksUnavailable, Modifier.heightIn(min = 320.dp), action = AkiAction(Copy.Home.picksTryAgain) { scope.launch { model.load(app.engine) } })
                    else Box(Modifier.fillMaxWidth().heightIn(min = 200.dp), contentAlignment = Alignment.Center) { AkiSpinner() }
                }
            } else {
                val kinds = model.kinds
                if (kinds.size > 1) {
                    item { KindPills(listOf(AkiChoice<String?>(null, Copy.Home.picksAll)) + kinds.map { AkiChoice<String?>(it, kindLabel(it)) }, model.kind, { model.filter(it) }) }
                }
                val lists = model.lists(now)
                if (lists.isEmpty()) {
                    item {
                        val chosen = model.kind
                        val showAll = chosen?.let { AkiAction(Copy.Home.picksShowAllKinds) { model.filter(null) } }
                        AkiEmptyState(chosen?.let { Copy.Home.picksNothingForKind(kindLabel(it)) } ?: Copy.Home.picksEmptyTitle, Copy.Home.picksNothing, Modifier.heightIn(min = 320.dp), action = showAll)
                    }
                }
                for (list in lists) {
                    // A card tapped: which list it is in, where it ranks and what kind it is, never its title.
                    val open = { pick: PickView ->
                        val rank = list.picks.indexOfFirst { it == pick } + 1
                        Events.pickOpened(
                            AnalyticsPickList.entries.first { it.value == list.id },
                            rank,
                            AnalyticsPickKind.entries.firstOrNull { it.value == pick.kind } ?: AnalyticsPickKind.Manga,
                        )
                        router.push(PickRoute(pick))
                    }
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
            }
        }
    }
}
