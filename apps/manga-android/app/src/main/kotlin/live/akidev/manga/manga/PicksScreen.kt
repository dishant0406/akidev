package live.akidev.manga.manga

import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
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
    LaunchedEffect(Unit) { model.load(app.engine) }
    val now = System.currentTimeMillis()
    val view = model.picks
    val ago = view?.generatedMs?.takeIf { it > 0 }?.let { DateUtils.getRelativeTimeSpanString(it, now, DateUtils.MINUTE_IN_MILLIS).toString() }
    val open = { pick: PickView -> router.push(PickRoute(pick)) }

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
                    else AkiSpinner(Modifier.heightIn(min = 200.dp))
                }
            } else {
                val kinds = model.kinds
                if (kinds.size > 1) {
                    item { KindPills(listOf(AkiChoice<String?>(null, Copy.Home.picksAll)) + kinds.map { AkiChoice<String?>(it, kindLabel(it)) }, model.kind, { model.kind = it }) }
                }
                val lists = model.lists(now)
                if (lists.isEmpty()) {
                    item {
                        val chosen = model.kind
                        val showAll = chosen?.let { AkiAction(Copy.Home.picksShowAllKinds) { model.kind = null } }
                        AkiEmptyState(chosen?.let { Copy.Home.picksNothingForKind(kindLabel(it)) } ?: Copy.Home.picksEmptyTitle, Copy.Home.picksNothing, Modifier.heightIn(min = 320.dp), action = showAll)
                    }
                }
                for (list in lists) {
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
