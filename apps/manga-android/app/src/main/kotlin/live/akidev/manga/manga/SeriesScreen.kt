package live.akidev.manga.manga

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.offset
import kotlinx.coroutines.launch
import live.akidev.manga.app.LocalApp
import live.akidev.manga.app.LocalRouter
import live.akidev.manga.app.Sharing
import live.akidev.manga.app.ReaderRoute
import live.akidev.manga.app.SeriesRef
import live.akidev.manga.app.SeriesRoute
import live.akidev.manga.app.rememberPhotoPicker
import live.akidev.manga.app.shortDate
import live.akidev.manga.design.*
import live.akidev.manga.sources.SignInSheet
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import uniffi.akimanga.ChapterEntry
import java.text.NumberFormat

private enum class SeriesTab { Chapters, Bookmarks, Details }

/** The sheet or dialog over a series: only one is open at a time. */
private enum class SeriesPopup { Moving, Categories, Forgetting }

/** A series: a full-width picture with its title, and a sheet that rises over it with the chapters. */
@Composable
fun SeriesScreen(ref: SeriesRef) {
    val app = LocalApp.current
    val router = LocalRouter.current
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    val view = LocalView.current
    val reduceMotion = akiReduceMotion()
    val series = remember(ref) { SeriesModel(app, ref) }
    var tab by remember { mutableStateOf(SeriesTab.Chapters) }
    var popup by remember { mutableStateOf<SeriesPopup?>(null) }
    val chooseCover = rememberPhotoPicker { series.setCover(it) }
    val open = { target: ReaderTarget -> router.push(ReaderRoute(ref, series.chapters, target)) }
    // A locked chapter asks for the account first, when there is one to sign in to; any other opens at its place.
    var signingIn by remember { mutableStateOf(false) }
    var waiting by remember { mutableStateOf<ReaderTarget?>(null) }
    val openChapter = { chapter: ChapterEntry ->
        val next = ReaderTarget(chapter.id, (chapter.page ?: 0u).toInt())
        if (series.asksToSignIn(chapter)) {
            waiting = next
            signingIn = true
        } else {
            open(next)
        }
    }

    LaunchedEffect(Unit) { series.load() }
    // Back from the reader the page finds where the person got to.
    LaunchedEffect(router.top) { if ((router.top as? SeriesRoute)?.ref === ref) series.refreshProgress() }

    val list = rememberLazyListState()
    AkiGlassMotion(list.isScrollInProgress)
    // The picture is under the status bar until the page has scrolled past it.
    val onPicture by remember { derivedStateOf { list.firstVisibleItemIndex == 0 && list.firstVisibleItemScrollOffset < 200 } }
    AkiLightStatusBar(on = (router.top as? SeriesRoute)?.ref === ref && onPicture)

    Box(Modifier.fillMaxSize()) {
        AkiRefreshable({ series.load(force = true) }, Modifier.fillMaxSize()) {
            LazyColumn(Modifier.fillMaxSize().akiGlassSource(), list, contentPadding = androidx.compose.foundation.layout.PaddingValues(bottom = 0.dp)) {
                item { Hero(series) }
                sheet(series, tab, { tab = it }, open, openChapter, scope)
            }
        }
        // Pinned over the scrolling page, so back is always there and always takes the tap.
        Controls(series, onSaved = {
            scope.launch {
                val saved = series.toggleSaved()
                view.announceForAccessibility(if (saved) Copy.Series.addedToLibrary else Copy.Series.removedFromLibrary)
                if (saved) {
                    haptic.performHapticFeedback(HapticFeedbackType.Confirm)
                    if (series.putOnSaveCategory()) popup = SeriesPopup.Categories
                }
            }
        }, onCategories = { popup = SeriesPopup.Categories }, onCover = chooseCover, onMove = { popup = SeriesPopup.Moving }, onForget = { popup = SeriesPopup.Forgetting }, scope = scope)
        AnimatedVisibility(
            series.resumable != null, Modifier.align(Alignment.BottomCenter),
            enter = if (reduceMotion) fadeIn() else slideInVertically { it } + fadeIn(), exit = if (reduceMotion) fadeOut() else slideOutVertically { it } + fadeOut(),
        ) {
            series.resumable?.let { next ->
                AkiButton(next.label, Modifier.navigationBarsPadding().padding(horizontal = 24.dp, vertical = 12.dp), icon = "play-solid", variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, lines = 1) { open(next.target) }
            }
        }
    }

    if (signingIn) SignInSheet(ref.source, onSignedIn = { waiting?.let(open) }) { signingIn = false }
    series.problem?.let { AkiAlert(Copy.Series.couldNotDownloadChapters, it) { series.problem = null } }
    when (popup) {
        SeriesPopup.Moving -> MigrateSheet(ref, onMoved = { router.back() }) { popup = null }
        SeriesPopup.Categories -> CategoryPicker(listOf(ref.source to ref.id), onDismiss = { popup = null })
        SeriesPopup.Forgetting -> AkiConfirm(Copy.Series.deleteDataQuestion(ref.title), Copy.Series.deleteDataHint, Copy.Series.deleteData, { popup = null }) {
            series.forget()
            router.back()
        }
        null -> {}
    }
}

private val HeroHeight = 470.dp

@Composable
private fun Hero(series: SeriesModel) {
    val app = LocalApp.current
    val colors = Aki.colors
    Box(Modifier.fillMaxWidth().height(HeroHeight)) {
        // The picture is a glass source of its own, so the badges on it show the picture (see AkiBillboard).
        Box(Modifier.fillMaxSize().akiGlassSource(layer = -0.5f)) {
            AkiImage(series.cover, Modifier.fillMaxSize(), placeholder = 1.4f, free = true)
            Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(colors.scrimTop, Color.Transparent, colors.scrimBottom))))
        }
        Column(Modifier.align(Alignment.BottomStart).widthIn(max = 720.dp).padding(start = 20.dp, end = 20.dp, bottom = 46.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (series.chapters.isNotEmpty()) AkiBadge(chaptersLabel(series.chapters.size.toUInt()) ?: "", icon = "list", style = AkiBadgeStyle.Glass)
                series.statusText?.let { AkiBadge(it, icon = "clock", style = AkiBadgeStyle.Glass) }
                AkiBadge(app.name(series.ref.source), icon = "sources", style = AkiBadgeStyle.Glass)
            }
            AkiText(series.detail?.title ?: series.ref.title, AkiTextStyle.Display, tone = AkiTone.OnMedia, isHeading = true)
            val authors = series.detail?.authors.orEmpty()
            if (authors.isNotEmpty()) AkiText(authors.joinToString(", "), AkiTextStyle.Caption, tone = AkiTone.OnMedia)
        }
    }
}

/** Back, save and more: glass circles over the picture. */
@Composable
private fun Controls(
    series: SeriesModel,
    onSaved: () -> Unit,
    onCategories: () -> Unit,
    onCover: () -> Unit,
    onMove: () -> Unit,
    onForget: () -> Unit,
    scope: kotlinx.coroutines.CoroutineScope,
) {
    val router = LocalRouter.current
    val app = LocalApp.current
    val chapters = series.chapters
    // A series from a source is shared as the source and the series; a comic that came from a file, as the file.
    val share = {
        val title = series.detail?.title ?: series.ref.title
        app.sharing = Sharing(title) {
            listOf(
                if (series.ref.source == "device") app.engine.shareComic(series.ref.id, title)
                else app.engine.shareCard(series.ref.source, series.ref.id, title, series.detail?.cover ?: series.ref.cover),
            )
        }
    }
    Row(Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 16.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        AkiIconButton("back", Copy.Series.back, onMedia = true) { router.back() }
        Box(Modifier.weight(1f))
        AkiIconButton(
            if (series.saved) "bookmark-solid" else "bookmark", if (series.saved) Copy.Library.removeFromLibrary else Copy.Series.addToLibrary,
            tint = if (series.saved) Aki.colors.primary else null, onMedia = true, onClick = onSaved,
        )
        AkiMenu(
            "more", Copy.Series.moreOptions, onMedia = true, items = listOf(
                AkiMenuItem(Copy.Home.markAllAsRead, "check") { series.markAll(read = true) },
                AkiMenuItem(Copy.Series.markAllAsUnread, "check") { series.markAll(read = false) },
                AkiMenuItem(Copy.Series.downloadUnreadChapters, "download") { scope.launch { series.download(chapters.filter { !it.finished && it.id !in series.kept }) } },
                AkiMenuItem(Copy.Series.refresh, "refresh") { scope.launch { series.load(force = true) } },
                AkiMenuItem(Copy.Series.share, "share", onClick = share),
                AkiMenuItem(Copy.Library.changeCategories, "folder", onClick = onCategories),
                AkiMenuItem(Copy.Series.chooseCover, "image", onClick = onCover),
                AkiMenuItem(Copy.Series.resetCover, "refresh") { series.clearCover() },
                AkiMenuItem(Copy.Library.moveToAnotherSource, "swap", onClick = onMove),
                AkiMenuItem(Copy.Series.deleteSeriesData, "trash", destructive = true, onClick = onForget),
            ),
        )
    }
}

// ---- the sheet over the picture -----------------------------------------------------------------------------------------------

/** The sheet's rows are items of the page, each on the page colour; the first has the rounded top that rises over the picture. */
private fun LazyListScope.sheet(series: SeriesModel, tab: SeriesTab, onTab: (SeriesTab) -> Unit, open: (ReaderTarget) -> Unit, openChapter: (ChapterEntry) -> Unit, scope: kotlinx.coroutines.CoroutineScope) {
    item {
        Box(Modifier.fillMaxWidth().offset(y = (-30).dp), contentAlignment = Alignment.TopCenter) {
            // The page colour is a glass source between the picture and the page, so the tabs show it and not the picture behind the sheet.
            Box(Modifier.matchParentSize().akiGlassSource(layer = -0.25f).background(Aki.colors.background, RoundedCornerShape(topStart = Aki.sheetRadius, topEnd = Aki.sheetRadius)))
            AkiTabs(
                listOf(AkiChoice(SeriesTab.Chapters, Copy.Series.chapters), AkiChoice(SeriesTab.Bookmarks, Copy.Series.bookmarks), AkiChoice(SeriesTab.Details, Copy.Series.details)), tab, onTab,
                Modifier.widthIn(max = 720.dp).padding(start = 20.dp, end = 20.dp, top = 22.dp, bottom = 18.dp),
            )
        }
    }
    val error = series.error
    when {
        tab == SeriesTab.Bookmarks -> bookmarkRows(series, open)
        error != null && series.chapters.isEmpty() -> sheetItem {
            AkiEmptyState(error.title, error.message, Modifier.heightIn(min = 260.dp), action = AkiAction(Copy.Home.tryAgain) { scope.launch { series.load(force = true) } })
        }
        tab == SeriesTab.Chapters && series.chapters.isEmpty() && !series.loading -> sheetItem {
            val name = LocalApp.current.name(series.ref.source)
            AkiEmptyState(
                Copy.Series.nothingToReadHere,
                Copy.Series.noChaptersInLanguage(name),
                Modifier.heightIn(min = 280.dp),
            )
        }
        tab == SeriesTab.Chapters -> chapterRows(series, openChapter, scope)
        else -> sheetItem { Details(series) }
    }
    item { Box(Modifier.fillMaxWidth().height(120.dp).offset(y = (-30).dp).background(Aki.colors.background)) }
}

/** One row of the sheet: on the page colour, at the page's width, pulled up under the rounded top. */
@Composable
private fun SheetRow(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxWidth().offset(y = (-30).dp).background(Aki.colors.background), contentAlignment = Alignment.TopCenter) {
        Box(Modifier.widthIn(max = 720.dp).padding(horizontal = 20.dp, vertical = 6.dp)) { content() }
    }
}

private fun LazyListScope.sheetItem(content: @Composable () -> Unit) {
    item { SheetRow(content) }
}

private fun LazyListScope.chapterRows(series: SeriesModel, openChapter: (ChapterEntry) -> Unit, scope: kotlinx.coroutines.CoroutineScope) {
    if (series.chapters.isEmpty() && series.loading) sheetItem { AkiListSkeleton(rows = 4) }
    items(series.chapters.size, key = { series.chapters[it].id }) { index ->
        val chapter = series.chapters[index]
        val download = if (chapter.id in series.kept) AkiMenuItem(Copy.Series.deleteDownload, "trash", destructive = true) { series.removeDownload(chapter) }
        else AkiMenuItem(Copy.Series.download, "download") { scope.launch { series.download(listOf(chapter)) } }
        SheetRow {
            AkiTapMenu(listOf(download), onClick = { openChapter(chapter) }) {
                AkiListCard(
                    series.cover, series.label(chapter), chapterName(chapter.number, chapter.title),
                    badges = listOfNotNull(shortDate(chapter.dateMs), chapter.scanlator), dimmed = chapter.finished,
                ) { if (series.isLocked(chapter)) LockMark(if (series.asksToSignIn(chapter)) Copy.Series.lockedSignIn else Copy.Series.locked) else ReadMark(chapter, series) }
            }
        }
    }
}

/** The state mark, in the place of the read mark: the whole row opens the sign-in. */
@Composable
private fun LockMark(label: String) {
    Box(Modifier.size(48.dp).semantics { contentDescription = label }, contentAlignment = Alignment.Center) {
        AkiIcon("lock-solid", size = 20.dp, tone = AkiTone.Muted)
    }
}

@Composable
private fun ReadMark(chapter: ChapterEntry, series: SeriesModel) {
    Box(Modifier.size(48.dp).akiPress(label = if (chapter.finished) Copy.Series.markAsUnread(chapterName(chapter.number, chapter.title)) else Copy.Series.markAsRead(chapterName(chapter.number, chapter.title))) { series.toggleRead(chapter) }, contentAlignment = Alignment.Center) {
        AkiIcon(if (chapter.finished) "check-solid" else "check", size = 22.dp, tone = if (chapter.finished) AkiTone.Text else AkiTone.Muted)
    }
}

private fun LazyListScope.bookmarkRows(series: SeriesModel, open: (ReaderTarget) -> Unit) {
    if (series.bookmarks.isEmpty()) sheetItem { AkiEmptyState(Copy.Series.noBookmarksYet, Copy.Series.bookmarkHint, Modifier.heightIn(min = 260.dp)) }
    items(series.bookmarks.size) { index ->
        val mark = series.bookmarks[index]
        // A mark in a chapter the list does not hold cannot be opened: it says so, and can still be removed.
        val listed = series.chapters.any { it.id == mark.chapter }
        val card: @Composable () -> Unit = {
            AkiListCard(series.cover, Copy.Series.pageNumber((mark.page + 1u).toInt()), if (listed) chapterName(mark.chapterNumber, mark.chapterTitle) else Copy.Series.bookmarkChapterGone, badges = listOfNotNull(shortDate(mark.createdMs))) {
                Box(Modifier.size(48.dp).akiPress(label = Copy.Series.removeBookmark((mark.page + 1u).toInt())) { series.removeBookmark(mark) }, contentAlignment = Alignment.Center) { AkiIcon("trash", size = 22.dp, tone = AkiTone.Muted) }
            }
        }
        SheetRow {
            if (listed) AkiTap({ open(ReaderTarget(mark.chapter, mark.page.toInt(), mark.offset)) }) { card() } else card()
        }
    }
}

@Composable
private fun Details(series: SeriesModel) {
    val app = LocalApp.current
    var expanded by remember { mutableStateOf(false) }
    val detail = series.detail
    Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
        detail?.description?.let { description ->
            AkiCard(padding = 16.dp) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    AkiText(description, AkiTextStyle.Body, lines = if (expanded) null else 6)
                    AkiButton(if (expanded) Copy.Series.showLess else Copy.Home.showMore, variant = AkiButtonVariant.Ghost, size = AkiButtonSize.Small) { expanded = !expanded }
                }
            }
        }
        AkiCard(padding = 4.dp) {
            Info(Copy.Series.status, series.statusText ?: Copy.Series.unknown)
            Info(Copy.Series.author, detail?.authors?.takeIf { it.isNotEmpty() }?.joinToString(", ") ?: Copy.Series.unknown)
            Info(Copy.Series.source, app.name(series.ref.source))
            Info(Copy.Series.chapters, NumberFormat.getInstance().format(series.chapters.size))
        }
        if (detail != null && detail.tags.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { for (tag in detail.tags) AkiBadge(tag) }
    }
}

@Composable
private fun Info(name: String, value: String) {
    Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}.padding(horizontal = 12.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        AkiText(name, AkiTextStyle.Caption, Modifier.weight(1f), tone = AkiTone.Muted)
        AkiText(value, AkiTextStyle.BodyStrong, align = androidx.compose.ui.text.style.TextAlign.End, tabular = true)
    }
}
