package live.akidev.manga.share

import live.akidev.manga.analytics.*
import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import kotlinx.coroutines.launch
import java.text.NumberFormat
import live.akidev.manga.app.LocalApp
import live.akidev.manga.app.PendingCard
import live.akidev.manga.app.Sharing
import live.akidev.manga.app.describe
import live.akidev.manga.design.*
import uniffi.akimanga.ShareCard
import uniffi.akimanga.ShareOffered
import uniffi.akimanga.SharePeer

/**
 * Sending to a phone on the same Wi-Fi, and receiving from one, in one sheet. Opening it makes this phone visible and ready to receive;
 * closing it goes quiet. With nothing to send it only receives, and shows the code the other phone scans.
 */
@Composable
fun ShareSheet(sharing: Sharing, onDismiss: () -> Unit) {
    val app = LocalApp.current
    val model = remember { ShareModel(app, sharing) }
    TrackScreen(AnalyticsScreen.ShareSheet)
    val view = LocalView.current
    // The Wi-Fi must stay up while a file is on its way.
    DisposableEffect(Unit) {
        view.keepScreenOn = true
        onDispose { view.keepScreenOn = false }
    }
    LaunchedEffect(Unit) { model.open() }
    DisposableEffect(Unit) { onDispose { model.close() } }
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val askCamera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted -> if (granted) model.startScanning() else model.cameraDenied() }
    val scan = {
        val allowed = ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
        if (allowed) model.startScanning() else askCamera.launch(Manifest.permission.CAMERA)
    }
    // A temporary Wi-Fi needs "Nearby devices" (Android 13 and newer) or Location (older); the person is asked only here.
    val wifiPermission = if (Build.VERSION.SDK_INT >= 33) Manifest.permission.NEARBY_WIFI_DEVICES else Manifest.permission.ACCESS_FINE_LOCATION
    val makeNetwork = { scope.launch { model.makeNetwork() }; Unit }
    val askWifi = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted -> if (granted) makeNetwork() else model.networkDenied() }
    val startNetwork = {
        if (ContextCompat.checkSelfPermission(context, wifiPermission) == PackageManager.PERMISSION_GRANTED) makeNetwork() else askWifi.launch(wifiPermission)
    }

    AkiSheet(onDismiss) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(start = 24.dp, end = 24.dp, top = 12.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                AkiText(if (model.receiving) Copy.Share.receive else Copy.Share.send, AkiTextStyle.Title, Modifier.semantics { heading() })
                model.label?.let { AkiText(if (model.ready) it else Copy.Share.gettingReady(it), AkiTextStyle.Body, tone = AkiTone.Muted, lines = 1) }
            }
            val coming = model.incoming?.takeIf { it.step == IncomingStep.Receiving }
            val state = model.state
            when {
                model.received != null -> Finished("check", model.received.orEmpty(), Copy.Share.done, onDismiss)
                coming != null -> Working(Copy.Share.receivingFrom(coming.from), coming.fraction, false, null, model::stopReceiving)
                state is SendState.Joining -> Working(Copy.Share.joiningWifi, null, false, null, model::stopSending)
                state is SendState.Connected -> Working(Copy.Share.connectedWaiting(state.to.alias), null, false, null, model::stopSending)
                state is SendState.Waiting -> Working(Copy.Share.waitingFor(state.to.alias), null, false, null, model::stopSending)
                state is SendState.Sending -> Working(Copy.Share.sendingTo(state.to.alias), state.fraction, true, Copy.Share.keepAkidevOpen, model::stopSending)
                state is SendState.Done -> Finished("check", Copy.Share.sentTo(state.to.alias), Copy.Share.done, onDismiss)
                state is SendState.Failed -> Finished(null, state.message, Copy.Home.tryAgain, model::again, Copy.Sources.cancel, onDismiss)
                state is SendState.Scanning -> Scan(model, state.denied)
                model.receiving -> Receive(model, scan, startNetwork)
                else -> Choose(model, scan, startNetwork)
            }
        }
        // Inside the sheet: a dialog drawn outside it would sit behind the sheet's own window.
        model.incoming?.takeIf { it.step == IncomingStep.Asked }?.let { asked ->
            val what = asked.files.joinToString(", ") { what(it, Formatter.formatFileSize(context, it.size.toLong())) }
            AkiQuestion(Copy.Share.wantsToSendYou(asked.from, what), Copy.Share.onlyAcceptFromKnown, Copy.Share.accept, Copy.Share.decline, { model.answer(true) }, { model.answer(false) })
        }
        model.newSource?.let { pending ->
            AkiQuestion(Copy.Share.addSourceQuestion(pending.card.sourceName), sourceMessage(pending.card), Copy.Share.addSourceButton, Copy.Sources.cancel, { model.answerSource(true) }, { model.answerSource(false) })
        }
        model.message?.let { AkiAlert(it.title, it.message, model::closeMessage) }
    }
}

private fun what(file: ShareOffered, size: String): String = when (file.kind) {
    "book" -> Copy.Share.whatBook(file.name, size)
    "comic" -> Copy.Share.whatComic(file.name, size)
    "card" -> Copy.Share.whatSeries(file.name.removeSuffix(".akidev.json"))
    else -> Copy.Share.whatFile(file.name, size)
}

/** What the person is told before a source from another phone is added: it is code that runs on this phone. */
private fun sourceMessage(card: ShareCard): String {
    val source = if (card.languages.isEmpty()) card.sourceName else Copy.Share.sourceWithLanguages(card.sourceName, card.languages.joinToString(", "))
    val adult = if (card.nsfw) Copy.Share.markedAdult else null
    val from = card.repo?.let { Copy.Share.fromRepository(it) } ?: Copy.Share.addedByHand
    val details = listOfNotNull(adult, from).joinToString(" ")
    return Copy.Share.sourceMessage(card.title, source, details)
}

/** The code the other phone scans, and who this phone is. */
@Composable
private fun Receive(model: ShareModel, scan: () -> Unit, startNetwork: () -> Unit) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        val code = model.code
        when {
            code != null -> {
                QrCode(code)
                AkiText(if (model.network != null) Copy.Share.privateHelp else Copy.Share.askThemToScan, tone = AkiTone.Muted, align = TextAlign.Center)
                AkiText(Copy.Share.visibleAs(model.alias), AkiTextStyle.Caption, tone = AkiTone.Muted)
            }
            model.startup != Startup.Starting -> AkiText(Copy.Share.connectToWifiToReceive, tone = AkiTone.Muted, align = TextAlign.Center)
            else -> AkiSpinner()
        }
        if (model.startup != Startup.Starting) {
            AkiButton(Copy.Share.scanACode, variant = AkiButtonVariant.Ghost, icon = "qr", onClick = scan)
            NetworkButton(model, startNetwork)
        }
    }
}

/** "Use a temporary Wi-Fi" makes a temporary Wi-Fi; while there is one, the way back to the ordinary Wi-Fi. */
@Composable
private fun NetworkButton(model: ShareModel, startNetwork: () -> Unit) {
    when {
        model.making -> AkiSpinner(label = Copy.Share.startingWifi)
        model.network != null -> AkiButton(Copy.Share.useSharedWifi, variant = AkiButtonVariant.Ghost, fullWidth = true, onClick = model::endNetwork)
        else -> AkiButton(Copy.Share.useTemporaryWifi, variant = AkiButtonVariant.Ghost, fullWidth = true, onClick = startNetwork)
    }
}


/** Who to send to: the phones found, one tap each. With a temporary Wi-Fi up, its code instead: the phone that scans it is who gets the send. */
@Composable
private fun Choose(model: ShareModel, scan: () -> Unit, startNetwork: () -> Unit) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        val code = model.code
        if (model.network != null && code != null) {
            QrCode(code)
            AkiText(Copy.Share.privateHelp, tone = AkiTone.Muted, align = TextAlign.Center)
        } else if (model.peers.isEmpty()) {
            Column(Modifier.fillMaxWidth().padding(vertical = 20.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                AkiSpinner(label = null)
                AkiText(Copy.Share.lookingNearby, tone = AkiTone.Muted)
                if (model.startup == Startup.Lonely) AkiText(Copy.Share.cannotSeePhone, AkiTextStyle.Caption, tone = AkiTone.Muted, align = TextAlign.Center)
            }
        } else {
            for (peer in model.peers) PersonRow(peer, model.ready) { model.send(peer) }
        }
        AkiButton(Copy.Share.scanTheirCode, icon = "qr", fullWidth = true, onClick = scan)
        if (model.startup != Startup.Starting) NetworkButton(model, startNetwork)
    }
}

@Composable
private fun PersonRow(peer: SharePeer, enabled: Boolean, onClick: () -> Unit) {
    AkiRow(peer.alias, Modifier.akiPress(label = peer.alias, enabled = enabled, onClick = onClick), icon = "share", showsChevron = true)
}

/** The camera, looking for the other phone's code; or, with the camera not allowed, the way to allow it. */
@Composable
private fun Scan(model: ShareModel, denied: Boolean) {
    val context = LocalContext.current
    TrackScreen(AnalyticsScreen.ShareScan)
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (denied) {
            AkiText(Copy.Share.cameraOff, tone = AkiTone.Muted, align = TextAlign.Center)
            AkiButton(Copy.Share.openSettings, variant = AkiButtonVariant.Ghost, size = AkiButtonSize.Small) {
                context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)))
            }
        } else {
            QrScanner(model::codeScanned, Modifier.fillMaxWidth().height(210.dp).clip(RoundedCornerShape(28.dp)))
            model.scanNote?.let { AkiText(it, AkiTextStyle.Caption, Modifier.semantics { liveRegion = LiveRegionMode.Assertive }, tone = AkiTone.Destructive, align = TextAlign.Center) }
        }
        AkiButton(Copy.Sources.cancel, variant = AkiButtonVariant.Ghost, size = AkiButtonSize.Small, onClick = model::again)
    }
}

/** A send, or a receive, under way: a spinner or a bar, [percent] of it for a send, and the way to stop it. */
@Composable
private fun Working(title: String, fraction: Double?, percent: Boolean, note: String?, cancel: () -> Unit) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (fraction == null) AkiSpinner(label = null)
        AkiText(title, AkiTextStyle.Heading, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, align = TextAlign.Center, isHeading = true)
        if (fraction != null) AkiProgressBar(fraction, label = Copy.Share.progress)
        if (fraction != null && percent) AkiText(NumberFormat.getPercentInstance().format(fraction), AkiTextStyle.Caption, tone = AkiTone.Muted, tabular = true)
        AkiButton(Copy.Sources.cancel, variant = AkiButtonVariant.Ghost, size = AkiButtonSize.Small, onClick = cancel)
        note?.let { AkiText(it, AkiTextStyle.Caption, tone = AkiTone.Muted) }
    }
}

/** How it ended: a mark (when it went well), one sentence, one main button and, if it needs one, a quiet second. */
@Composable
private fun Finished(icon: String?, text: String, main: String, onMain: () -> Unit, other: String? = null, onOther: () -> Unit = {}) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp)) {
        icon?.let { AkiIcon(it, size = 44.dp) }
        AkiText(text, AkiTextStyle.Heading, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, align = TextAlign.Center)
        AkiButton(main, variant = AkiButtonVariant.Primary, onClick = onMain)
        other?.let { AkiButton(it, variant = AkiButtonVariant.Ghost, size = AkiButtonSize.Small, onClick = onOther) }
    }
}

/**
 * "Add this series?" for a series another phone shared from a source. When the source is new here it is code that decides which site the
 * app contacts, so the person sees its name and where it comes from before anything is kept.
 */
@Composable
fun CardSheet(pending: PendingCard, onDismiss: () -> Unit) {
    val app = LocalApp.current
    val scope = rememberCoroutineScope()
    val card = pending.card
    var adding by remember { mutableStateOf(false) }
    AkiSheet(onDismiss) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            AkiText(Copy.Share.addSeriesQuestion(card.title), AkiTextStyle.Title, Modifier.semantics { heading() })
            AkiText(Copy.Share.anotherPhoneShared(card.sourceName), AkiTextStyle.Body, tone = AkiTone.Muted)
            AkiCard(padding = 4.dp) {
                AkiRow(card.sourceName, subtitle = if (!card.nsfw) card.languages.joinToString(", ").uppercase() else if (card.languages.isEmpty()) Copy.Share.adultTag else Copy.Sources.repositoryLanguagesAdult(card.languages.joinToString(", ").uppercase()))
            }
            AkiText(card.repo?.let { Copy.Share.noSourceYetFrom(it) } ?: Copy.Share.noSourceYetWithSeries, AkiTextStyle.Caption, tone = AkiTone.Muted)
            AkiText(Copy.Share.sourceDecides, AkiTextStyle.Caption, tone = AkiTone.Muted)
            AkiButton(Copy.Share.addSourceAndSeries, variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, fullWidth = true) {
                if (adding) return@AkiButton
                adding = true
                scope.launch {
                    try {
                        app.engine.shareAddCard(pending.path)
                        app.refresh()
                        app.notice = live.akidev.manga.app.Problem(Copy.Share.seriesAdded, Copy.Settings.fileAddedToLibrary(card.title))
                    } catch (failure: Exception) {
                        app.notice = describe(failure)
                    }
                    onDismiss()
                }
            }
            AkiButton(Copy.Sources.cancel, fullWidth = true, onClick = onDismiss)
        }
    }
}
