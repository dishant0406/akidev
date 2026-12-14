package live.akidev.manga.manga

import live.akidev.manga.analytics.*
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import kotlinx.coroutines.launch
import live.akidev.manga.app.AppTab
import live.akidev.manga.app.LocalApp
import live.akidev.manga.app.LocalRouter
import live.akidev.manga.app.PickRoute
import live.akidev.manga.app.SeriesRef
import live.akidev.manga.app.SeriesRoute
import live.akidev.manga.design.*
import uniffi.akimanga.PickSourceView
import uniffi.akimanga.PickView

private val HeroHeight = 420.dp

private fun statusLabel(status: String?) = when (status) {
    "RELEASING" -> Copy.Home.picksOngoing
    "FINISHED" -> Copy.Home.picksFinished
    "HIATUS" -> Copy.Home.picksOnHiatus
    "CANCELLED" -> Copy.Home.picksCancelled
    "NOT_YET_RELEASED" -> Copy.Home.picksSoon
    else -> null
}

/**
 * One pick, built like a series: a full-width cover with the title on it, and a sheet that rises over it with the one thing to do,
 * the facts, the synopsis, why people talk about it, and last, where the person's sources have it.
 */
@Composable
fun PickDetailScreen(pick: PickView) {
    val app = LocalApp.current
    val router = LocalRouter.current
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    var attempt by remember { mutableIntStateOf(0) }
    val search = remember(pick.anilist, app.sourcesKey, attempt) { PickSearch(app.visibleSources) }
    LaunchedEffect(search) { search.run(app.engine, pick) }
    // Only the end of the search is said aloud, not each source that answers.
    LaunchedEffect(search.running) {
        if (!search.running && search.sources.isNotEmpty()) {
            view.announceForAccessibility(Copy.Home.picksFoundIn(search.foundCount, search.sources.size))
            Events.pickSourceSearched(search.rows.size)
        }
    }
    var versions by remember { mutableStateOf<ReadRow?>(null) }
    val push = { row: ReadRow, match: SourceMatch -> router.push(SeriesRoute(SeriesRef(row.source.id, match.card.id, match.card.title, match.card.cover))) }
    val openSeries = { row: ReadRow, match: SourceMatch -> Events.pickReadStarted(AnalyticsPickReadFrom.List); push(row, match) }
    val openBest = { row: ReadRow, match: SourceMatch -> Events.pickReadStarted(AnalyticsPickReadFrom.BestMatch); push(row, match) }
    val addSource = { router.clear(); app.tab = AppTab.Sources }

    val list = rememberLazyListState()
    AkiGlassMotion(list.isScrollInProgress)
    // The picture is under the status bar until the page has scrolled past it.
    val onPicture by remember { derivedStateOf { list.firstVisibleItemIndex == 0 && list.firstVisibleItemScrollOffset < 200 } }
    AkiLightStatusBar(on = (router.top as? PickRoute)?.pick === pick && onPicture)

    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize().akiGlassSource(), list) {
            item { Hero(pick) }
            item { Top { MainAction(search, openBest, addSource) } }
            sheetItem { Facts(pick) }
            pick.summary?.takeIf { it.isNotBlank() }?.let { sheetItem { Synopsis(it) } }
            if (pick.sources.isNotEmpty()) sheetItem { Why(pick) }
            where(search, pick, openSeries, { versions = it }, addSource, { attempt++ }, { scope.launch { search.retry(app.engine, pick) } })
            // The rows are pulled up 30 dp, so the page colour is drawn 30 dp above this last item: it fills the list to its end with no gap.
            item {
                val page = Aki.colors.background
                Box(Modifier.fillMaxWidth().height(90.dp).drawBehind { drawRect(page, Offset(0f, -30.dp.toPx()), Size(size.width, size.height + 30.dp.toPx())) })
            }
        }
        // Pinned over the scrolling page, so back is always there and always takes the tap.
        Row(Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 16.dp, vertical = 4.dp)) {
            AkiIconButton("back", Copy.Series.back, onMedia = true) { router.back() }
        }
    }

    versions?.let { row -> Versions(row, { openSeries(row, it) }) { versions = null } }
}

// ---- the cover and the sheet -----------------------------------------------------------------------------------------------

@Composable
private fun Hero(pick: PickView) {
    val colors = Aki.colors
    Box(Modifier.fillMaxWidth().height(HeroHeight)) {
        // The picture is a glass source of its own, so the glass back button on it shows the picture.
        Box(Modifier.fillMaxSize().akiGlassSource(layer = -0.5f)) {
            AkiImage(pick.cover, Modifier.fillMaxSize(), placeholder = 1.4f, free = true)
            Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(colors.scrimTop, Color.Transparent, colors.scrimBottom))))
        }
        Column(Modifier.align(Alignment.BottomStart).widthIn(max = 720.dp).padding(start = 20.dp, end = 20.dp, bottom = 46.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            AkiText(pick.title, AkiTextStyle.Display, tone = AkiTone.OnMedia, lines = 3, isHeading = true)
            if (pick.tags.isNotEmpty()) AkiText(pick.tags.take(3).joinToString(" · "), AkiTextStyle.Caption, tone = AkiTone.OnMedia, lines = 1)
        }
    }
}

/** The first row of the sheet: it has the rounded top that rises over the cover. */
@Composable
private fun Top(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxWidth().offset(y = (-30).dp), contentAlignment = Alignment.TopCenter) {
        // The page colour is a glass source between the cover and the page, so the glass button shows it and not the cover behind the sheet.
        Box(Modifier.matchParentSize().akiGlassSource(layer = -0.25f).background(Aki.colors.background, RoundedCornerShape(topStart = Aki.sheetRadius, topEnd = Aki.sheetRadius)))
        Box(Modifier.widthIn(max = 720.dp).padding(start = 20.dp, end = 20.dp, top = 22.dp, bottom = 12.dp)) { content() }
    }
}

/** One row of the sheet: on the page colour, at the page's width, pulled up under the rounded top. */
@Composable
private fun SheetRow(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxWidth().offset(y = (-30).dp).background(Aki.colors.background), contentAlignment = Alignment.TopCenter) {
        Box(Modifier.widthIn(max = 720.dp).fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp)) { content() }
    }
}

private fun LazyListScope.sheetItem(content: @Composable () -> Unit) {
    item { SheetRow(content) }
}

// ---- the one action --------------------------------------------------------------------------------------------------------

/** One thing to do: while the search runs a status (not a button), then "Read on {source}", or "Add a source" when nothing has it. */
@Composable
private fun MainAction(search: PickSearch, open: (ReadRow, SourceMatch) -> Unit, addSource: () -> Unit) {
    val chosen = search.chosen
    val face = Modifier.fillMaxWidth().heightIn(min = 52.dp)
    when {
        chosen != null -> AkiButton(Copy.Home.picksReadOn(chosen.source.name), face, icon = "play-solid", variant = AkiButtonVariant.Primary, fullWidth = true) { open(chosen, chosen.best) }
        search.running -> Row(face.background(Aki.colors.secondary, CircleShape).semantics(mergeDescendants = true) {}, horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
            AkiSpinner(label = null)
            AkiText(Copy.Home.picksLooking(search.sources.size), AkiTextStyle.BodyStrong)
        }
        else -> AkiButton(Copy.Home.picksAddSource, face, variant = AkiButtonVariant.Primary, fullWidth = true, onClick = addSource)
    }
}

// ---- facts, synopsis, why --------------------------------------------------------------------------------------------------

/** Kind, status, year and rating: the label over the value, in one soft card. A fact that is not known is left out. */
@Composable
private fun Facts(pick: PickView) {
    val cells = listOfNotNull(
        Copy.Home.picksFactKind to kindLabel(pick.kind),
        statusLabel(pick.status)?.let { Copy.Home.picksFactStatus to it },
        pick.year?.let { Copy.Home.picksFactYear to it.toString() },
        pick.rating?.let { Copy.Home.picksFactRating to it.toInt().toString() },
    )
    // With very large text four cells side by side would break words: then each fact is one line, the label left and the value right.
    val stacked = LocalDensity.current.fontScale > 1.3f
    AkiCard(padding = 14.dp) {
        if (stacked) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((label, value) in cells) {
                Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, verticalAlignment = Alignment.CenterVertically) {
                    AkiText(label, AkiTextStyle.Caption, Modifier.weight(1f), tone = AkiTone.Muted)
                    AkiText(value, AkiTextStyle.BodyStrong, align = TextAlign.End, tabular = true)
                }
            }
        } else Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((label, value) in cells) {
                Column(Modifier.weight(1f).semantics(mergeDescendants = true) {}, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    AkiText(label, AkiTextStyle.Caption, tone = AkiTone.Muted, align = TextAlign.Center)
                    AkiText(value, AkiTextStyle.BodyStrong, align = TextAlign.Center, tabular = true)
                }
            }
        }
    }
}

/** Three lines, and "More" opens the rest in place. */
@Composable
private fun Synopsis(text: String) {
    var expanded by remember { mutableStateOf(false) }
    Column {
        AkiText(text, AkiTextStyle.Body, lines = if (expanded) null else 3)
        if (text.length > 110) TextAction(if (expanded) Copy.Series.showLess else Copy.Home.picksMore) { expanded = !expanded }
    }
}

/** The threads and reels that name the title: each opens in the browser. */
@Composable
private fun Why(pick: PickView) {
    val uriHandler = LocalUriHandler.current
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            AkiText(Copy.Home.picksWhy, AkiTextStyle.Heading, isHeading = true)
            AkiText(Copy.Home.picksThreads(pick.mentions.toInt()), AkiTextStyle.Caption, tone = AkiTone.Muted)
        }
        for (source in pick.sources) WhyRow(source) {
            AnalyticsPickLink.entries.firstOrNull { it.value == source.kind }?.let { Events.pickLinkOpened(it) }
            uriHandler.openUri(source.url)
        }
    }
}

@Composable
private fun WhyRow(source: PickSourceView, onClick: () -> Unit) {
    val instagram = source.kind == "instagram"
    val kind = if (instagram) Copy.Home.picksInstagram else Copy.Home.picksReddit
    // Some labels are only the kind itself: then the line under it names the site, so one text is never shown twice.
    val second = if (source.label.equals(kind, ignoreCase = true)) source.url.toUri().host.orEmpty().removePrefix("www.") else kind
    AkiTap(onClick, Modifier.semantics(mergeDescendants = true) {}) {
        AkiCard(padding = 10.dp) {
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(40.dp).background(Aki.colors.secondary, RoundedCornerShape(Aki.thumbRadius)), contentAlignment = Alignment.Center) {
                    AkiIcon(if (instagram) "play-solid" else "chats", size = 18.dp)
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    AkiText(source.label, AkiTextStyle.BodyStrong, lines = 2)
                    if (second.isNotEmpty()) AkiText(second, AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 1)
                }
                AkiIcon("forward", size = 13.dp, tone = AkiTone.Muted)
            }
        }
    }
}

// ---- where you can read it -------------------------------------------------------------------------------------------------

/** The last part: its height changes while sources answer, so nothing below it can be pushed. Rows are added at the bottom and never move. */
private fun LazyListScope.where(
    search: PickSearch,
    pick: PickView,
    open: (ReadRow, SourceMatch) -> Unit,
    onVersions: (ReadRow) -> Unit,
    addSource: () -> Unit,
    searchAgain: () -> Unit,
    retry: () -> Unit,
) {
    sheetItem { WhereHeader(search) }
    items(search.rows, key = { it.source.id }) { row ->
        SheetRow {
            MatchCard(row.best, row.source.name, { open(row, row.best) }, more = row.found.size - 1, onMore = { onVersions(row) })
        }
    }
    // A row of the final height stands in until the search ends, so the page below it does not jump.
    if (search.running) sheetItem {
        Row(Modifier.fillMaxWidth().height(92.dp).background(Aki.colors.surface, RoundedCornerShape(Aki.cardRadius)), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) { AkiSpinner(label = null) }
    }
    if (!search.running) {
        if (search.sources.isEmpty()) sheetItem {
            AkiCard(padding = 16.dp) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    AkiText(Copy.Home.picksNoSources, AkiTextStyle.Heading, isHeading = true)
                    AkiText(Copy.Home.picksNoSourcesBody, AkiTextStyle.Caption, tone = AkiTone.Muted)
                    AkiButton(Copy.Home.picksAddSource, onClick = addSource)
                }
            }
        } else if (search.rows.isEmpty() && search.failed.size < search.sources.size) sheetItem {
            AkiCard(padding = 16.dp) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    AkiText(Copy.Home.picksNotInYours, AkiTextStyle.Heading, isHeading = true)
                    AkiText(Copy.Home.picksSearchedFor(search.sources.size, pick.title), AkiTextStyle.Caption, tone = AkiTone.Muted)
                    AkiButton(Copy.Home.picksSearchAgain, onClick = searchAgain)
                }
            }
        }
        if (search.rows.isNotEmpty() && search.missing.isNotEmpty()) sheetItem { NotIn(search) }
        if (search.failed.isNotEmpty()) sheetItem { Failures(search, retry) }
    }
    if (search.cannotSearch > 0) sheetItem { AkiText(Copy.Home.picksCannotSearch(search.cannotSearch), AkiTextStyle.Caption, tone = AkiTone.Muted) }
}

/** The title, and one status line that is always there (when there is a search), so its height never changes. */
@Composable
private fun WhereHeader(search: PickSearch) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        AkiText(Copy.Home.picksWhere, AkiTextStyle.Heading, isHeading = true)
        if (search.sources.isNotEmpty()) Row(Modifier.heightIn(min = 20.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (search.running) AkiSpinner(Modifier.size(14.dp), label = null)
            AkiText(
                if (search.running) Copy.Home.picksSearched(search.answered, search.sources.size) else Copy.Home.picksFoundIn(search.foundCount, search.sources.size),
                AkiTextStyle.Caption, tone = AkiTone.Muted,
            )
        }
    }
}

/** A source that has the title: its cover, its clean title, where it is and how many chapters, and a chip when it is not the plain series. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MatchCard(match: SourceMatch, sourceName: String, onOpen: () -> Unit, more: Int = 0, onMore: () -> Unit = {}) {
    val chips = listOfNotNull(if (match.match.exact) null else Copy.Home.picksSimilar) + match.match.labels
    val chapters = match.card.chapters?.toInt()?.takeIf { it > 0 }?.let { Copy.Home.picksChapters(it) }
    // One thing to a screen reader; the versions chip is a custom action, not a second stop.
    val describe = Modifier.semantics(mergeDescendants = true) {
        if (more > 0) customActions = listOf(CustomAccessibilityAction(Copy.Home.picksMoreVersions(more)) { onMore(); true })
    }
    AkiTap(onOpen, describe) {
        AkiCard(padding = 10.dp) {
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                AkiImage(match.card.cover, Modifier.width(48.dp).clip(RoundedCornerShape(Aki.thumbRadius)), placeholder = 1.5f, fill = true)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    AkiText(match.match.title, AkiTextStyle.Heading, lines = 2)
                    AkiText(listOfNotNull(sourceName, chapters).joinToString(" · "), AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 2)
                    if (chips.isNotEmpty() || more > 0) FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (chip in chips) Chip(chip)
                        if (more > 0) Chip(Copy.Home.picksMoreVersions(more), Modifier.akiPress(onClick = onMore).akiTouchTarget(48.dp))
                    }
                }
                AkiIcon("forward", size = 13.dp, tone = AkiTone.Muted)
            }
        }
    }
}

/** A flat grey chip. Its text is the page's text colour: the muted one is too pale on this grey. */
@Composable
private fun Chip(text: String, modifier: Modifier = Modifier) {
    Box(modifier) {
        Box(Modifier.background(Aki.colors.secondary, CircleShape).padding(horizontal = 10.dp, vertical = 5.dp)) { AkiText(text, AkiTextStyle.CaptionStrong, lines = 1) }
    }
}

/** The sources that answered and do not have it: a quiet line that opens their names. */
@Composable
private fun NotIn(search: PickSearch) {
    var open by remember { mutableStateOf(false) }
    Column {
        TextAction(Copy.Home.picksNotInSources(search.missing.size), muted = true) { open = !open }
        if (open) AkiText(search.missing.joinToString(", ") { it.name }, AkiTextStyle.Caption, tone = AkiTone.Muted)
    }
}

/** Sources that did not answer: what went wrong in plain words, near them, and one way to ask them again. */
@Composable
private fun Failures(search: PickSearch, retry: () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        AkiText(Copy.Home.picksCouldNotSearch(search.failed.size), AkiTextStyle.CaptionStrong, tone = AkiTone.Muted)
        // One or two sources: each with its cause. More than that: the names in one line, so the page does not fill with the same sentence.
        if (search.failed.size <= 2) for ((source, why) in search.failed) AkiText("${source.name} · $why", AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 2)
        else AkiText(search.failed.joinToString(", ") { it.first.name }, AkiTextStyle.Caption, tone = AkiTone.Muted)
        TextAction(Copy.Home.picksTryAgain, onClick = retry)
    }
}

/** A line of text that is pressed: 48 dp high, with no button look. */
@Composable
private fun TextAction(text: String, muted: Boolean = false, onClick: () -> Unit) {
    AkiTap(onClick) {
        Box(Modifier.heightIn(min = 48.dp), contentAlignment = Alignment.CenterStart) {
            AkiText(text, if (muted) AkiTextStyle.Caption else AkiTextStyle.BodyStrong, tone = if (muted) AkiTone.Muted else AkiTone.Text)
        }
    }
}

// ---- more versions ---------------------------------------------------------------------------------------------------------

/** Every match one source has for the title, in a sheet: one tap opens it. */
@Composable
private fun Versions(row: ReadRow, open: (SourceMatch) -> Unit, onDismiss: () -> Unit) {
    AkiSheet(onDismiss) {
        AkiText(row.source.name, AkiTextStyle.Title, Modifier.padding(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 12.dp).fillMaxWidth(), isHeading = true)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            for (match in row.found) MatchCard(match, row.source.name, { onDismiss(); open(match) })
        }
    }
}
