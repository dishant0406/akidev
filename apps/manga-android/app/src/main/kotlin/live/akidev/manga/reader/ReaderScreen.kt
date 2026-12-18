package live.akidev.manga.reader

import android.app.Activity
import android.content.pm.ActivityInfo
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import kotlinx.coroutines.launch
import live.akidev.manga.app.LocalApp
import live.akidev.manga.app.LocalRouter
import live.akidev.manga.app.OrientationLock
import live.akidev.manga.app.ReaderBackground
import live.akidev.manga.app.ReaderRoute
import live.akidev.manga.app.ReadingMode
import live.akidev.manga.design.*
import live.akidev.manga.design.Copy

/**
 * The reader: a long strip, or pages turned left to right or right to left, with pinch zoom. Chrome is glass and hides on tap. Where the
 * person is (chapter, page, how far down it) is saved as they read.
 */
@Composable
fun ReaderScreen(route: ReaderRoute) {
    val app = LocalApp.current
    val scope = rememberCoroutineScope()
    val view = LocalView.current
    val reader = remember(route) { ReaderModel(app, route.ref, route.chapters, route.target, scope) }
    var sheet by remember { mutableStateOf<ReaderSheet?>(null) }

    LaunchedEffect(Unit) { reader.open(reader.current, reader.page, reader.restore?.offset ?: 0.0) }
    // The status and navigation bars go away with the controls.
    LaunchedEffect(reader.chrome) {
        val window = (view.context as Activity).window
        val bars = WindowCompat.getInsetsController(window, view)
        bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        if (reader.chrome) bars.show(WindowInsetsCompat.Type.systemBars()) else bars.hide(WindowInsetsCompat.Type.systemBars())
    }
    DisposableEffect(app.prefs.keepAwake || reader.autoScrolling) {
        view.keepScreenOn = app.prefs.keepAwake || reader.autoScrolling
        onDispose { view.keepScreenOn = false }
    }
    DisposableEffect(app.prefs.orientation) {
        val activity = view.context as Activity
        activity.requestedOrientation = when (app.prefs.orientation) {
            OrientationLock.Auto -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            OrientationLock.Portrait -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
            OrientationLock.Landscape -> ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE
        }
        onDispose { activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED }
    }
    DisposableEffect(Unit) {
        onDispose {
            reader.flush()
            val window = (view.context as Activity).window
            WindowCompat.getInsetsController(window, view).show(WindowInsetsCompat.Type.systemBars())
        }
    }

    AkiTheme(dark = true) {
        Box(Modifier.fillMaxSize().background(if (app.prefs.readerBackground == ReaderBackground.Black) Aki.colors.stage else Aki.colors.stageAlt)) {
            // The page starts under the status bar while it shows, as on iOS; hiding the bars gives the room back.
            Box(Modifier.fillMaxSize().statusBarsPadding().akiGlassSource()) {
                val error = reader.error
                if (reader.segments.isNotEmpty()) {
                    reader.screenWidthPx = view.width
                    reader.screenHeightPx = view.height
                    if (reader.mode == ReadingMode.Strip) StripReader(reader) else PagedReader(reader)
                } else if (error != null) {
                    AkiEmptyState(error.title, error.message, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, action = AkiAction(Copy.Home.tryAgain) { scope.launch { reader.open(reader.current, reader.page, 0.0) } })
                }
            }
            // One loader for the whole opening: while the chapter's pages are fetched, and while the strip is put at your place.
            if (reader.error == null && (reader.segments.isEmpty() || (reader.mode == ReadingMode.Strip && reader.restoring))) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { AkiOpeningLoader(reader.chapter(reader.current)?.let { reader.label(it) }) }
            }
            AnimatedVisibility(reader.chrome, Modifier.align(Alignment.TopCenter), enter = fadeIn(), exit = fadeOut()) { TopBar(reader, onChapters = { sheet = ReaderSheet.Chapters }, onSettings = { sheet = ReaderSheet.Settings }) }
            AnimatedVisibility(reader.chrome && reader.currentSegment != null, Modifier.align(Alignment.BottomCenter), enter = fadeIn(), exit = fadeOut()) { BottomBar(reader, onChapters = { sheet = ReaderSheet.Chapters }) }
        }
    }

    // Sheets follow the app's own look, not the reader's black.
    when (sheet) {
        ReaderSheet.Settings -> ReaderSettingsSheet(reader) { sheet = null }
        ReaderSheet.Chapters -> ReaderChaptersSheet(reader, onOpen = { chapter ->
            sheet = null
            // Opens where the person was in it, or at its start.
            scope.launch { reader.open(chapter.id, (chapter.page ?: 0u).toInt(), 0.0) }
        }) { sheet = null }
        null -> {}
    }
}

/** The sheet over the reader: only one is open at a time. */
private enum class ReaderSheet { Settings, Chapters }

@Composable
private fun TopBar(reader: ReaderModel, onChapters: () -> Unit, onSettings: () -> Unit) {
    val router = LocalRouter.current
    val scrim = Aki.colors.scrimStrong
    AkiReaderTopBar {
        AkiIconButton("back", Copy.Series.back, onMedia = true, scrim = scrim) { router.back() }
        AkiBarTitle(reader.ref.title, reader.chapter(reader.current)?.let { reader.label(it) }, Copy.Series.chapters, onChapters, scrim)
        if (reader.mode == ReadingMode.Strip) {
            AkiIconButton(if (reader.autoScrolling) "pause" else "play", if (reader.autoScrolling) Copy.Reader.stopAutoScroll else Copy.Reader.startAutoScroll, onMedia = true, scrim = scrim) { reader.toggleAutoScroll() }
        }
        AkiIconButton("sliders", Copy.Reader.readerSettings, onMedia = true, scrim = scrim, onClick = onSettings)
    }
}

@Composable
private fun BottomBar(reader: ReaderModel, onChapters: () -> Unit) {
    val scope = rememberCoroutineScope()
    val scrim = Aki.colors.scrimStrong
    val count = reader.currentSegment?.pages?.images?.size ?: 0
    Row(
        Modifier.fillMaxWidth().widthIn(max = 640.dp).navigationBarsPadding().padding(bottom = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
    ) {
        reader.older(reader.current)?.let { older -> AkiIconButton("previous", Copy.Reader.previousChapter, onMedia = true, scrim = scrim) { scope.launch { reader.open(older.id, 0, 0.0) } } }
        AkiIconButton("list", Copy.Series.chapters, onMedia = true, scrim = scrim, onClick = onChapters)
        val shownPage = minOf(reader.page + 1, maxOf(count, 1))
        AkiText("$shownPage / $count", AkiTextStyle.Caption, Modifier.semantics { contentDescription = Copy.Reader.pageOfCount(shownPage, count) }.akiGlass(AkiShapes.pill(44.dp), tint = scrim).padding(horizontal = 18.dp, vertical = 12.dp), tone = AkiTone.OnMedia, tabular = true)
        AkiIconButton(
            if (reader.isBookmarked) "bookmark-solid" else "bookmark", if (reader.isBookmarked) Copy.Series.removeBookmark(reader.page + 1) else Copy.Reader.addBookmark,
            tint = if (reader.isBookmarked || reader.otherPageMarked) Aki.colors.primary else null, onMedia = true, scrim = scrim,
        ) { reader.toggleBookmark() }
        reader.newer(reader.current)?.let { newer -> AkiIconButton("next", Copy.Reader.nextChapter, onMedia = true, scrim = scrim) { scope.launch { reader.open(newer.id, 0, 0.0) } } }
    }
}
