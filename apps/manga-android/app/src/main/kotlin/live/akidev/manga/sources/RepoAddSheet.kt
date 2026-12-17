package live.akidev.manga.sources

import live.akidev.manga.analytics.*
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.core.net.toUri
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import live.akidev.manga.app.AppTab
import live.akidev.manga.app.LocalApp
import live.akidev.manga.app.PendingRepo
import live.akidev.manga.app.Problem
import live.akidev.manga.app.describe
import live.akidev.manga.design.*
import uniffi.akimanga.RepoView
import uniffi.akimanga.SourceState

/** What the address offers: still loading, not loadable, or the repository to look at. */
private sealed interface RepoPreview {
    data object Loading : RepoPreview
    data class Failed(val problem: Problem) : RepoPreview
    data class Ready(val view: RepoView) : RepoPreview
}

/**
 * "Add a repository": shows what an address offers before anything is kept. A repository is code that decides which sites the app
 * contacts, so the person sees its name, whether it is signed and what it lists.
 */
@Composable
fun RepoAddSheet(pending: PendingRepo, onDismiss: () -> Unit) {
    val model = LocalApp.current
    val scope = rememberCoroutineScope()
    var preview by remember { mutableStateOf<RepoPreview>(RepoPreview.Loading) }
    var adding by remember { mutableStateOf(false) }
    var attempt by remember { mutableStateOf(0) }
    TrackScreen(AnalyticsScreen.RepoAddSheet)

    LaunchedEffect(attempt) {
        preview = RepoPreview.Loading
        preview = try { RepoPreview.Ready(model.engine.previewRepo(pending.address)) } catch (failure: Exception) { RepoPreview.Failed(describe(failure, Copy.Sources.couldNotReadRepository)) }
    }

    AkiSheet(onDismiss) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                AkiLogo(size = 36.dp)
                AkiText(Copy.Sources.addRepository, AkiTextStyle.Title, Modifier.semantics { heading() })
            }
            val state = preview
            if (state is RepoPreview.Failed) {
                AkiEmptyState(state.problem.title, state.problem.message, Modifier.heightIn(min = 240.dp), action = AkiAction(Copy.Home.tryAgain) { attempt += 1 })
            } else if (state is RepoPreview.Ready) {
                val loaded = state.view
                AkiText(loaded.info.name, AkiTextStyle.Heading)
                AkiText(Copy.Sources.fromHost(pending.address.toUri().host ?: pending.address), AkiTextStyle.Caption, tone = AkiTone.Muted)
                AkiText(if (loaded.info.signed) Copy.Sources.repositoryPreviewSigned else Copy.Sources.repositoryPreviewNotSigned, AkiTextStyle.Caption, tone = AkiTone.Muted)
                // One tap adds the list and installs every source in it (adult sources stay off until the person turns them on). A link may also
                // name one source: that one is installed too, whatever it is.
                val toInstall = loaded.sources.filter { (!it.nsfw || it.id == pending.source) && (it.state == SourceState.NOT_INSTALLED || it.state == SourceState.UPDATE_AVAILABLE) }
                AkiButton(if (adding) Copy.Sources.adding else Copy.Sources.addAllSources, variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, fullWidth = true, enabled = !adding) {
                    if (adding) return@AkiButton
                    adding = true
                    scope.launch {
                        var listIsIn = false
                        try {
                            val added = model.engine.addRepo(pending.address)
                            listIsIn = true
                            model.listAdded(pending.address, pending.via, true)
                            for (source in toInstall) {
                                model.engine.installFromRepo(added.info.base, source.id)
                                Events.sourceInstalled(AnalyticsSourceInstallVia.List, ok = true)
                            }
                            model.refresh()
                            model.tab = AppTab.Sources
                            onDismiss()
                        } catch (failure: Exception) {
                            if (failure is CancellationException) throw failure
                            if (listIsIn) Events.sourceInstalled(AnalyticsSourceInstallVia.List, ok = false, failure = Analytics.errorKind(failure))
                            else model.listAdded(pending.address, pending.via, false, failure)
                            preview = RepoPreview.Failed(describe(failure, Copy.Sources.couldNotAddRepository))
                        }
                        adding = false
                    }
                }
                AkiCard(padding = 4.dp) {
                    for (source in loaded.sources) {
                        AkiRow(source.name, subtitle = if (source.nsfw) Copy.Sources.repositoryLanguagesAdult(source.languages.joinToString(", ").uppercase()) else source.languages.joinToString(", ").uppercase())
                    }
                }
                AkiText(Copy.Sources.repositoryDisclaimer, AkiTextStyle.Caption, tone = AkiTone.Muted)
            } else {
                Box(Modifier.fillMaxWidth().heightIn(min = 160.dp), contentAlignment = Alignment.Center) { AkiSpinner(label = Copy.Sources.loadingRepository) }
            }
            AkiButton(Copy.Sources.cancel, variant = AkiButtonVariant.Ghost, fullWidth = true, onClick = onDismiss)
        }
    }
}
