package live.akidev.manga.sources

import live.akidev.manga.analytics.*
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import live.akidev.manga.app.AppTab
import live.akidev.manga.app.LocalApp
import live.akidev.manga.app.Problem
import live.akidev.manga.app.describe
import live.akidev.manga.design.*
import uniffi.akimanga.SourceInfo

/** Where the pasted source is: not checked, being checked, found to be this source, or not good. */
private sealed interface PasteStep {
    data object Idle : PasteStep
    data object Checking : PasteStep
    data class Found(val source: SourceInfo) : PasteStep
    data class Failed(val problem: Problem) : PasteStep
}

/**
 * "Add a source": a source pasted in by hand, or read from the [address] a link carried, shown before anything is kept. Most sources
 * come from a repository; this is for one written on its own.
 */
@Composable
fun SourceAddSheet(address: String?, onDismiss: () -> Unit) {
    val model = LocalApp.current
    val scope = rememberCoroutineScope()
    var text by remember { mutableStateOf("") }
    var step by remember { mutableStateOf<PasteStep>(PasteStep.Idle) }
    var installing by remember { mutableStateOf(false) }
    val json = text.trim()
    TrackScreen(AnalyticsScreen.SourceAddSheet)

    fun check() {
        if (step == PasteStep.Checking || json.isEmpty()) return
        step = PasteStep.Checking
        scope.launch {
            step = try { PasteStep.Found(model.engine.previewSource(json)) } catch (failure: Exception) { PasteStep.Failed(describe(failure)) }
        }
    }

    LaunchedEffect(address) {
        if (address == null) return@LaunchedEffect
        step = PasteStep.Checking
        step = try {
            text = model.engine.fetchSourceDocument(address)
            PasteStep.Found(model.engine.previewSource(text.trim()))
        } catch (failure: Exception) {
            PasteStep.Failed(describe(failure, Copy.Sources.couldNotReadSource))
        }
    }

    fun install() {
        if (installing || json.isEmpty()) return
        installing = true
        scope.launch {
            try {
                model.engine.installSource(json)
                Events.sourceInstalled(if (address != null) AnalyticsSourceInstallVia.Link else AnalyticsSourceInstallVia.File, ok = true)
                model.refresh()
                model.tab = AppTab.Sources
                onDismiss()
            } catch (failure: Exception) {
                Events.sourceInstalled(if (address != null) AnalyticsSourceInstallVia.Link else AnalyticsSourceInstallVia.File, ok = false, failure = Analytics.errorKind(failure))
                step = PasteStep.Failed(describe(failure))
            }
            installing = false
        }
    }

    AkiSheet(onDismiss) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                AkiLogo(size = 36.dp)
                AkiText(Copy.Sources.addSource, AkiTextStyle.Title, Modifier.semantics { heading() })
            }
            AkiText(Copy.Sources.pasteSourceHint, AkiTextStyle.Caption, tone = AkiTone.Muted)
            AkiTextArea(text, { text = it; step = PasteStep.Idle }, label = Copy.Sources.sourceText)

            val state = step
            if (state is PasteStep.Failed) {
                AkiEmptyState(state.problem.title, state.problem.message, Modifier.heightIn(min = 240.dp), action = AkiAction(Copy.Home.tryAgain) { check() })
            } else if (state is PasteStep.Found) {
                val found = state.source
                AkiCard(padding = 16.dp) {
                    AkiText(found.name, AkiTextStyle.Heading)
                    AkiText(if (found.nsfw) Copy.Sources.sourceLineAdult(found.languages.joinToString(", ").uppercase(), "${found.version}") else Copy.Sources.sourceLine(found.languages.joinToString(", ").uppercase(), "${found.version}"), AkiTextStyle.Caption, tone = AkiTone.Muted)
                }
                model.engine.installedOrigin(found.id)?.let { origin ->
                    AkiText(Copy.Sources.replacesSource(found.name, origin), AkiTextStyle.Caption, tone = AkiTone.Muted)
                }
                AkiButton(if (installing) Copy.Sources.installing else Copy.Sources.installSource, variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, fullWidth = true, enabled = !installing) { install() }
            } else {
                AkiButton(if (state == PasteStep.Checking) Copy.Sources.checking else Copy.Sources.checkSource, size = AkiButtonSize.Large, fullWidth = true, enabled = state != PasteStep.Checking && json.isNotEmpty()) { check() }
            }
            AkiText(Copy.Sources.sourceDisclaimer, AkiTextStyle.Caption, tone = AkiTone.Muted)
            AkiButton(Copy.Sources.cancel, variant = AkiButtonVariant.Ghost, fullWidth = true, onClick = onDismiss)
        }
    }
}
