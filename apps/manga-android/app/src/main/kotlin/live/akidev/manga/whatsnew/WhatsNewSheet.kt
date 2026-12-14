package live.akidev.manga.whatsnew

import android.content.ActivityNotFoundException
import android.content.Intent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import kotlinx.coroutines.delay
import live.akidev.manga.analytics.AnalyticsScreen
import live.akidev.manga.analytics.AnalyticsWhatsNewKind
import live.akidev.manga.analytics.Events
import live.akidev.manga.analytics.TrackScreen
import live.akidev.manga.design.*

/**
 * The news from PostHog: what is new in this version, or what this phone is missing because the store has a newer one (with a button to Google Play).
 * A round badge, the title and version, then the items as plain rows; the buttons stay at the foot while the list scrolls.
 * Closing it by a button, the cross or by pulling it down counts the same.
 */
@Composable
fun WhatsNewSheet(decision: WhatsNewDecision, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val (content, kind, version) = when (decision) {
        is WhatsNewDecision.New -> Triple(decision.content, AnalyticsWhatsNewKind.New, decision.version)
        is WhatsNewDecision.Missing -> Triple(decision.content, AnalyticsWhatsNewKind.Missing, decision.version)
        WhatsNewDecision.None -> return
    }
    val missing = kind == AnalyticsWhatsNewKind.Missing
    TrackScreen(AnalyticsScreen.WhatsNewSheet)
    LaunchedEffect(decision) { Events.whatsNewShown(kind, version) }
    fun close() {
        Events.whatsNewClosed(kind)
        onDismiss()
    }
    fun update() {
        Events.whatsNewUpdateTapped()
        try {
            context.startActivity(Intent(Intent.ACTION_VIEW, AppLinks.PLAY_APP.toUri()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: ActivityNotFoundException) {
            runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, AppLinks.PLAY_PAGE.toUri()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
        }
        close()
    }

    // Three items or more take the tall sheet, so the rows are not squeezed into half the screen.
    val tall = content.items.size >= 3
    AkiSheet(::close, full = tall) {
        Column(Modifier.fillMaxWidth().weight(1f, fill = tall)) {
            Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                AkiIconButton("close", Copy.WhatsNew.close, Modifier.align(Alignment.TopEnd), onClick = ::close)
            }
            Column(Modifier.weight(1f, fill = tall).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp)) {
                Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    AkiIconTile(if (missing) "up" else "sparkles", size = 64.dp, badge = true)
                    AkiText(content.title, AkiTextStyle.Title, Modifier.padding(top = 10.dp), align = TextAlign.Center, isHeading = true)
                    if (version.isNotEmpty()) AkiText(Copy.WhatsNew.version(version), AkiTextStyle.Caption, tone = AkiTone.Muted)
                }
                Column(Modifier.padding(top = 24.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                    content.items.forEachIndexed { place, item -> FadeUp(place) { ItemRow(item, missing) } }
                }
            }
            // The buttons are outside the scrolling part: they are always there.
            Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (missing) {
                    AkiButton(Copy.WhatsNew.update, variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, fullWidth = true, onClick = ::update)
                    AkiButton(Copy.WhatsNew.notNow, variant = AkiButtonVariant.Ghost, fullWidth = true, onClick = ::close)
                } else {
                    AkiButton(Copy.WhatsNew.gotIt, variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, fullWidth = true, onClick = ::close)
                }
            }
        }
    }
}

/** An icon in a soft tile, then the title (with its tag) and the words under it. No card. */
@Composable
private fun ItemRow(item: WhatsNewItem, missing: Boolean) {
    val tag = if (missing) Copy.WhatsNew.tagInUpdate else when (item.tag) {
        WhatsNewTag.New -> Copy.WhatsNew.tagNew
        WhatsNewTag.Improved -> Copy.WhatsNew.tagImproved
        WhatsNewTag.Fixed -> Copy.WhatsNew.tagFixed
        null -> null
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        AkiIconTile(item.icon)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                AkiText(item.title, AkiTextStyle.Heading, Modifier.weight(1f, fill = false))
                if (tag != null) AkiBadge(tag, style = if (item.tag == WhatsNewTag.New && !missing) AkiBadgeStyle.Primary else AkiBadgeStyle.Flat)
            }
            if (item.body.isNotEmpty()) AkiText(item.body, AkiTextStyle.Body, tone = AkiTone.Muted)
        }
    }
}

/** Fades up into place after the sheet is up, each row 40 ms after the one before. No move with Reduce motion. */
@Composable
private fun FadeUp(place: Int, content: @Composable () -> Unit) {
    val still = akiReduceMotion()
    val shown = remember { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(Unit) {
        if (still) return@LaunchedEffect
        delay(120L + place * 40L)
        shown.animateTo(1f, tween(200))
    }
    Box(Modifier.graphicsLayer { alpha = shown.value; translationY = (1f - shown.value) * 12.dp.toPx() }) { content() }
}
