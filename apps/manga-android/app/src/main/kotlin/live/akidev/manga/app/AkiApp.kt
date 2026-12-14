package live.akidev.manga.app

import live.akidev.manga.analytics.*
import live.akidev.manga.manga.LibraryTab
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.util.lerp
import live.akidev.manga.design.Aki
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import live.akidev.manga.design.AkiAlert
import live.akidev.manga.design.AkiBackdrop
import live.akidev.manga.design.AkiGlassMotion
import live.akidev.manga.design.AkiGlassScope
import live.akidev.manga.design.AkiDialogLayer
import live.akidev.manga.design.AkiDialogs
import live.akidev.manga.design.AkiMenuLayer
import live.akidev.manga.design.AkiMenus
import live.akidev.manga.design.LocalAkiDialogs
import live.akidev.manga.design.LocalAkiMenus
import live.akidev.manga.design.AkiTabBar
import live.akidev.manga.design.AkiTheme
import live.akidev.manga.books.BookReaderScreen
import live.akidev.manga.books.BooksBrowseScreen
import live.akidev.manga.books.BooksHomeScreen
import live.akidev.manga.books.BooksScreen
import live.akidev.manga.books.CatalogueScreen
import live.akidev.manga.books.HighlightsScreen
import live.akidev.manga.listen.VoiceChoiceScreen
import live.akidev.manga.listen.VoicesScreen
import live.akidev.manga.manga.HomeScreen
import live.akidev.manga.manga.LibraryScreen
import live.akidev.manga.manga.MangaHubScreen
import live.akidev.manga.manga.UpdatesScreen
import live.akidev.manga.manga.SeriesScreen
import live.akidev.manga.reader.ReaderScreen
import live.akidev.manga.share.CardSheet
import live.akidev.manga.share.ShareSheet
import live.akidev.manga.settings.SettingsScreen
import live.akidev.manga.sources.RepoAddSheet
import live.akidev.manga.sources.SourceAddSheet
import live.akidev.manga.sources.RepoScreen
import live.akidev.manga.sources.SourceSettingsScreen
import live.akidev.manga.sources.SourcesScreen
import live.akidev.manga.design.akiReduceMotion
import live.akidev.manga.whatsnew.WhatsNewSheet
import kotlinx.coroutines.delay

/** The whole app: the tabs with the floating bar, the screens pushed over them, and the first-run question. */
@Composable
fun AkiApp(model: AppModel) {
    val router = remember { Router { openedFrom(model) } }
    val menus = remember { AkiMenus() }
    val dialogs = remember { AkiDialogs() }
    val dark = when (model.prefs.appearance) {
        Appearance.System -> isSystemInDarkTheme()
        Appearance.Light -> false
        Appearance.Dark -> true
    }
    CompositionLocalProvider(LocalApp provides model, LocalRouter provides router, LocalAkiMenus provides menus, LocalAkiDialogs provides dialogs) {
        AkiTheme(dark) {
            AkiGlassScope(reduce = model.prefs.reduceGlass) {
                Box(Modifier.fillMaxSize()) {
                    AkiBackdrop()
                    Shell(model, router)
                    // A second link while a sheet is open replaces it: the sheet starts over for the new address.
                    model.pendingRepo?.let { pending -> key(pending) { RepoAddSheet(pending) { model.pendingRepo = null } } }
                    model.pendingSource?.let { pending -> key(pending) { SourceAddSheet(pending.address) { model.pendingSource = null } } }
                    model.pendingCard?.let { pending -> CardSheet(pending) { model.pendingCard = null } }
                    model.sharing?.let { sharing -> ShareSheet(sharing) { model.sharing = null } }
                    model.notice?.let { AkiAlert(it.title, it.message) { model.notice = null } }
                    NewsAndSurveys(model, router)
                    AnimatedVisibility(model.prefs.readerKind == null, enter = fadeIn(), exit = fadeOut()) { OnboardingScreen() }
                    AkiMenuLayer(menus)
                    AkiDialogLayer(dialogs)
                }
            }
        }
    }
}

/**
 * The What's New sheet and then a survey, one sheet at a time, and only over the tabs: never over onboarding, a pushed screen (the reader is one),
 * or another sheet. A survey waits until What's New has had its look.
 */
@Composable
private fun NewsAndSurveys(model: AppModel, router: Router) {
    val calm = model.prefs.readerKind != null && router.top == null && model.pendingRepo == null && model.pendingSource == null &&
        model.pendingCard == null && model.sharing == null && model.notice == null
    val news = model.whatsNew
    LaunchedEffect(calm, Analytics.flagsLoaded) {
        if (!calm) return@LaunchedEffect
        // The first screen gets a moment to fill in.
        delay(1500)
        news.check()
        // Flags can come late or never (offline): the survey does not wait for them for ever.
        if (!Analytics.flagsLoaded) delay(5000)
        news.settled = true
    }
    news.showing?.let { WhatsNewSheet(it, news::close) }
    val survey = SurveyHost.active
    if (survey != null && calm && news.settled && news.showing == null) SurveySheet(survey)
}

/** Where a series opens from, by the tab the person is on. */
private fun openedFrom(model: AppModel) = when (model.tab) {
    AppTab.Home -> if (model.discover.submitted.isNotEmpty()) AnalyticsOrigin.Search else AnalyticsOrigin.Home
    AppTab.Library -> if (model.libraryScreen.tab == LibraryTab.History) AnalyticsOrigin.History else AnalyticsOrigin.Library
    AppTab.Updates -> AnalyticsOrigin.Updates
    else -> AnalyticsOrigin.Other
}

@Composable
private fun Shell(model: AppModel, router: Router) {
    BackHandler(enabled = router.top != null) { router.back() }
    Box(Modifier.fillMaxSize()) {
        // The tab the person is on. Each tab is its own page; what a tab remembers (its titles, its scroll place) lives in the model.
        when (model.tab) {
            AppTab.Home -> if (model.prefs.readerKind == ReaderKind.Books) BooksHomeScreen() else HomeScreen()
            AppTab.Books -> BooksScreen()
            AppTab.Browse -> BooksBrowseScreen()
            AppTab.Library -> LibraryScreen()
            AppTab.Manga -> MangaHubScreen()
            AppTab.Updates -> UpdatesScreen()
            AppTab.Sources -> SourcesScreen()
        }
        val top = router.top
        val still = akiReduceMotion()
        AnimatedVisibility(
            top == null || !top.hidesTabBar, Modifier.align(Alignment.BottomCenter),
            enter = if (still) fadeIn() else slideInVertically { it } + fadeIn(),
            exit = if (still) fadeOut() else slideOutVertically { it } + fadeOut(),
        ) {
            val kind = model.prefs.readerKind
            AkiTabBar(
                model.tabs.map { it.item(kind, if (it == AppTab.Updates || it == AppTab.Manga) model.unreadTotal else 0) },
                model.tab, { Events.tabSelected(AnalyticsTab.valueOf(it.name)); model.tab = it }, Modifier.navigationBarsPadding().padding(bottom = 6.dp),
                onReselect = { if (it == AppTab.Home && kind != ReaderKind.Books) model.discover.goHome(router) },
            )
        }
        // Every pushed screen stays on the stack under the one on top, so going back finds each as it was.
        for (pushed in router.stack) key(pushed) { PushedScreen(pushed, router, isTop = pushed.route === top) }
    }
}

/** A pushed screen: it slides in from the right, over the page behind it, and slides out when it is taken off the stack. */
@Composable
private fun PushedScreen(pushed: Pushed, router: Router, isTop: Boolean) {
    val slide = remember { Animatable(1f) }
    val still = akiReduceMotion()
    AkiGlassMotion(slide.isRunning)
    LaunchedEffect(Unit) { slide.animateTo(0f, tween(320, easing = FastOutSlowInEasing)) }
    LaunchedEffect(pushed.leaving) {
        if (pushed.leaving) {
            slide.animateTo(1f, tween(260, easing = FastOutSlowInEasing))
            router.remove(pushed)
        }
    }
    // A series opened from a card grows out of it: the whole page is scaled down into the card's place and clipped to it, then both ease to full screen.
    val origin = pushed.origin.takeIf { !still }
    val cornerRadius = with(LocalDensity.current) { Aki.thumbRadius.toPx() }
    Box(
        Modifier.fillMaxSize()
            .then(
                if (origin == null) Modifier else Modifier.drawWithContent {
                    val p = 1f - slide.value
                    val area = Rect(lerp(origin.left, 0f, p), lerp(origin.top, 0f, p), lerp(origin.right, size.width, p), lerp(origin.bottom, size.height, p))
                    val corner = CornerRadius(lerp(cornerRadius, 0f, p))
                    clipPath(Path().apply { addRoundRect(RoundRect(area, corner)) }) { this@drawWithContent.drawContent() }
                },
            )
            .graphicsLayer {
                if (origin != null) {
                    val p = 1f - slide.value
                    val scale = lerp(origin.width / size.width, 1f, p)
                    transformOrigin = TransformOrigin(0f, 0f)
                    scaleX = scale
                    scaleY = scale
                    translationX = lerp(origin.left, 0f, p)
                    translationY = lerp(origin.top, 0f, p)
                    alpha = (p * 4f).coerceIn(0f, 1f)
                } else {
                    translationX = if (still) 0f else slide.value * size.width * 0.35f
                    alpha = 1f - slide.value
                }
            }
            // A screen under the top one is not drawn at all: it only keeps its state.
            .then(if (isTop || pushed.leaving) Modifier else Modifier.drawWithContent {}),
    ) {
        AkiBackdrop()
        TrackScreen(
            when (pushed.route) {
                is RepoRoute -> AnalyticsScreen.Repo
                is SourceSettingsRoute -> AnalyticsScreen.SourceSettings
                is SeriesRoute -> AnalyticsScreen.Series
                PicksRoute -> AnalyticsScreen.Picks
                is PickRoute -> AnalyticsScreen.PickDetail
                is ReaderRoute -> AnalyticsScreen.Reader
                SettingsRoute -> AnalyticsScreen.Settings
                is CatalogueRoute -> AnalyticsScreen.Catalogue
                VoicesRoute -> AnalyticsScreen.Voices
                VoiceChoiceRoute -> AnalyticsScreen.VoiceChoice
                is HighlightsRoute -> AnalyticsScreen.Highlights
                is BookReaderRoute -> AnalyticsScreen.BookReader
            },
        )
        when (val route = pushed.route) {
            is RepoRoute -> RepoScreen(route.repo)
            is SourceSettingsRoute -> SourceSettingsScreen(route.source)
            is SeriesRoute -> SeriesScreen(route.ref)
            PicksRoute -> live.akidev.manga.manga.PicksScreen()
            is PickRoute -> live.akidev.manga.manga.PickDetailScreen(route.pick)
            is ReaderRoute -> ReaderScreen(route)
            SettingsRoute -> SettingsScreen()
            is CatalogueRoute -> CatalogueScreen(route.ref)
            VoicesRoute -> VoicesScreen()
            VoiceChoiceRoute -> VoiceChoiceScreen()
            is HighlightsRoute -> HighlightsScreen(route.open)
            is BookReaderRoute -> BookReaderScreen(route)
        }
    }
}
