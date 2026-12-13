package live.akidev.manga.manga

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.text.style.TextOverflow
import live.akidev.manga.design.*
import uniffi.akimanga.PickView

private val HeroHeight = 346.dp
private const val RANKED_SHOWN = 5

private fun statusText(status: String?) = when (status) {
    "RELEASING" -> Copy.Home.picksOngoing
    "FINISHED" -> Copy.Home.picksFinished
    "HIATUS" -> Copy.Home.picksOnHiatus
    "CANCELLED" -> Copy.Home.picksCancelled
    "NOT_YET_RELEASED" -> Copy.Home.picksSoon
    else -> null
}

/** What a screen reader says for a card: the title, the kind, the rating, the threads and where they are. */
private fun describe(pick: PickView, lead: String? = null) = listOfNotNull(
    lead,
    pick.title,
    kindLabel(pick.kind),
    pick.rating?.let { Copy.Home.picksRating(it.toInt()) },
    Copy.Home.picksThreads(pick.mentions.toInt()),
    pick.from.takeIf { it.isNotBlank() },
).joinToString(", ")

/** The kind pills: All, Manhwa, ... in glass, the chosen one yellow. They wrap to a second line when the text is large, so no word is ever cut. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun KindPills(items: List<AkiChoice<String?>>, selection: String?, onSelect: (String?) -> Unit) {
    val haptic = LocalHapticFeedback.current
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (item in items) {
            val on = item.id == selection
            Box(
                Modifier.heightIn(min = 44.dp).akiGlass(AkiShapes.pill(44.dp), tint = if (on) Aki.colors.primary else null).akiPress(role = Role.RadioButton, selected = on) {
                    haptic.performHapticFeedback(HapticFeedbackType.SegmentTick)
                    onSelect(item.id)
                }.padding(horizontal = 18.dp),
                contentAlignment = Alignment.Center,
            ) {
                AkiText(item.title, if (on) AkiTextStyle.BodyStrong else AkiTextStyle.Caption, tone = if (on) AkiTone.OnPrimary else AkiTone.Text, lines = 1)
            }
        }
    }
}

/** A list's name, and under it one line that says how the list is made. */
@Composable
fun SectionHeader(title: String, hint: String?) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        AkiText(title, AkiTextStyle.Heading, isHeading = true)
        if (hint != null) AkiText(hint, AkiTextStyle.Caption, tone = AkiTone.Muted)
    }
}

// ---- new: the hero ---------------------------------------------------------------------------------------------------------

/** The new titles, one big card at a time. A counter says how many there are; there are no dots and nothing moves by itself. */
@Composable
fun Hero(picks: List<PickView>, open: (PickView) -> Unit) {
    val pager = rememberPagerState { picks.size }
    HorizontalPager(pager, Modifier.fillMaxWidth(), pageSpacing = 12.dp, key = { picks[it].anilist.toString() }) { index ->
        HeroCard(picks[index], index, picks.size, open)
    }
}

/** A chip on the dark picture: a quiet fill, no glass (glass is for controls). */
@Composable
private fun PictureChip(text: String, modifier: Modifier = Modifier) {
    Box(modifier.background(Aki.colors.onMedia.copy(alpha = 0.2f), CircleShape).padding(horizontal = 10.dp, vertical = 5.dp)) {
        AkiText(text, AkiTextStyle.CaptionStrong, tone = AkiTone.OnMedia, lines = 1, tabular = true)
    }
}

@Composable
private fun HeroCard(pick: PickView, index: Int, total: Int, open: (PickView) -> Unit) {
    val colors = Aki.colors
    val blurs = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val meta = listOfNotNull(pick.rating?.toInt()?.toString(), statusText(pick.status), pick.year?.toString()).joinToString(" · ")
    AkiTap({ open(pick) }, Modifier.fillMaxWidth(), squeeze = 0.98f, label = describe(pick, if (total > 1) Copy.Home.picksCounter(index + 1, total) else null)) {
        Box(Modifier.clearAndSetSemantics {}.akiZoomSource().fillMaxWidth().heightIn(min = HeroHeight).clip(RoundedCornerShape(Aki.cardRadius))) {
            // The cover itself, blurred, is the colour of the card, under two dark layers so white words read on any cover (and on a cover that did not load). Where the phone cannot blur (before Android 12) a stronger layer stands in.
            // It is drawn a quarter larger than the card, so the soft edge of the blur falls outside the card and is cut off.
            AkiImage(pick.cover, Modifier.matchParentSize().graphicsLayer { scaleX = 1.25f; scaleY = 1.25f }.then(if (blurs) Modifier.blur(28.dp, BlurredEdgeTreatment.Unbounded) else Modifier), free = true)
            Box(Modifier.matchParentSize().background(colors.scrim).background(if (blurs) colors.scrim else colors.scrimStrong))
            Box(Modifier.matchParentSize().background(Brush.verticalGradient(0.5f to Color.Transparent, 1f to colors.scrimBottom)))
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    AkiBadge(Copy.Home.picksBadgeNew, style = AkiBadgeStyle.Primary)
                    PictureChip(kindLabel(pick.kind))
                    Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                        if (total > 1) PictureChip(Copy.Home.picksCounter(index + 1, total))
                    }
                }
                // With a big font the words need the full width, so the cover sits above them instead of beside them.
                val stacked = LocalDensity.current.fontScale >= 1.4f
                val cover = Modifier.width(if (stacked) 110.dp else 132.dp).clip(RoundedCornerShape(Aki.thumbRadius))
                val words: @Composable (Modifier) -> Unit = { modifier ->
                    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        AkiText(pick.title, AkiTextStyle.Title, tone = AkiTone.OnMedia, lines = 3)
                        if (pick.tags.isNotEmpty()) AkiText(pick.tags.take(3).joinToString(" · "), AkiTextStyle.Caption, Modifier.alpha(0.8f), tone = AkiTone.OnMedia, lines = 2)
                        if (meta.isNotEmpty()) AkiText(meta, AkiTextStyle.Caption, Modifier.alpha(0.8f), tone = AkiTone.OnMedia, tabular = true)
                        FromLine(pick, AkiTone.OnMedia, Modifier.alpha(0.7f))
                    }
                }
                if (stacked) {
                    AkiImage(pick.cover, cover, placeholder = 1.5f, fill = true)
                    words(Modifier.fillMaxWidth())
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        AkiImage(pick.cover, cover, placeholder = 1.5f, fill = true)
                        words(Modifier.weight(1f))
                    }
                }
                pick.summary?.takeIf { it.isNotBlank() }?.let { AkiText(it, AkiTextStyle.Caption, Modifier.alpha(0.85f), tone = AkiTone.OnMedia, lines = 3) }
            }
        }
    }
}

/** Where people talk about it: a small chat mark and `r/manhwa · Instagram`. Plain words, no logos. */
@Composable
private fun FromLine(pick: PickView, tone: AkiTone, modifier: Modifier = Modifier) {
    if (pick.from.isBlank()) return
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        AkiIcon("chats", size = 13.dp, tone = tone)
        AkiText(pick.from, AkiTextStyle.Caption, tone = tone, lines = 1)
    }
}

// ---- now: wide cards -------------------------------------------------------------------------------------------------------

/** What is read right now: a cover and four short lines in a card; a bit of the next card shows, so it scrolls. */
@Composable
fun WideShelf(picks: List<PickView>, open: (PickView) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val width = (maxWidth * 0.86f).coerceAtMost(340.dp)
        LazyRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(picks, key = { it.anilist.toString() }) { WideCard(it, width, open) }
        }
    }
}

@Composable
private fun WideCard(pick: PickView, width: Dp, open: (PickView) -> Unit) {
    val line = listOfNotNull(kindLabel(pick.kind), pick.year?.toString()).joinToString(" · ")
    AkiTap({ open(pick) }, Modifier.width(width), squeeze = 0.98f, label = describe(pick)) {
        AkiCard(Modifier.clearAndSetSemantics {}, padding = 10.dp) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                AkiImage(pick.cover, Modifier.akiZoomSource().width(76.dp).clip(RoundedCornerShape(Aki.thumbRadius)), placeholder = 1.5f, fill = true)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    AkiText(pick.title, AkiTextStyle.BodyStrong, lines = 2, reserves = true)
                    AkiText(line, AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 1)
                    FromLine(pick, AkiTone.Muted)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(8.dp).background(Aki.colors.primary, CircleShape))
                        AkiText(Copy.Home.picksThreads(pick.mentions.toInt()), AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 1)
                    }
                }
            }
        }
    }
}

// ---- week: the ranked list -------------------------------------------------------------------------------------------------

/** The week's most talked about: the first five in one card with a big number each. The order is the job's score order, so the number is true. */
@Composable
fun RankedList(picks: List<PickView>, open: (PickView) -> Unit) {
    var all by remember { mutableStateOf(false) }
    val shown = if (all) picks else picks.take(RANKED_SHOWN)
    AkiCard(padding = 12.dp) {
        shown.forEachIndexed { index, pick ->
            if (index > 0) Box(Modifier.fillMaxWidth().padding(vertical = 2.dp).height(1.dp).background(Aki.colors.secondary))
            RankRow(index + 1, pick, open)
        }
        if (picks.size > RANKED_SHOWN) {
            AkiTap({ all = !all }, Modifier.padding(top = 4.dp), label = if (all) Copy.Home.picksShowLess else Copy.Home.picksShowAll(picks.size)) {
                Row(Modifier.heightIn(min = 48.dp).clearAndSetSemantics {}, horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    AkiText(if (all) Copy.Home.picksShowLess else Copy.Home.picksShowAll(picks.size), AkiTextStyle.BodyStrong)
                    if (!all) AkiIcon("forward", size = 12.dp, tone = AkiTone.Muted)
                }
            }
        }
    }
}

@Composable
private fun RankRow(rank: Int, pick: PickView, open: (PickView) -> Unit) {
    AkiTap({ open(pick) }, Modifier.fillMaxWidth(), squeeze = 0.98f, label = describe(pick, Copy.Ui.numberRank(rank))) {
        Row(Modifier.clearAndSetSemantics {}.heightIn(min = 92.dp).padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            // The numeral is the heavy face of the Numeral style at a smaller size; the column grows with the font, so a big font never cuts it.
            BasicText("$rank", Modifier.widthIn(min = 34.dp), style = akiTextStyle(AkiTextStyle.Numeral, Aki.colors.text, tabular = true).copy(fontSize = 28.sp, letterSpacing = 0.sp), maxLines = 1)
            AkiImage(pick.cover, Modifier.akiZoomSource().width(56.dp).clip(RoundedCornerShape(Aki.thumbRadius)), placeholder = 1.5f, fill = true)
            // With a big font there is room for the facts, not for the synopsis, so the synopsis goes and the facts may use two lines.
            val big = LocalDensity.current.fontScale >= 1.4f
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                AkiText(pick.title, AkiTextStyle.BodyStrong, lines = 2)
                if (!big) pick.summary?.takeIf { it.isNotBlank() }?.let { AkiText(it, AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 1) }
                AkiText(listOf(Copy.Home.picksThreads(pick.mentions.toInt()), pick.from).filter { it.isNotBlank() }.joinToString(" · "), AkiTextStyle.Caption, tone = AkiTone.Muted, lines = if (big) 2 else 1)
            }
            pick.rating?.let { Box(Modifier.background(Aki.colors.accentSoft, CircleShape).padding(horizontal = 10.dp, vertical = 4.dp)) { AkiText(it.toInt().toString(), AkiTextStyle.BodyStrong, tabular = true) } }
        }
    }
}

// ---- gems: posters ---------------------------------------------------------------------------------------------------------

/** Well rated and not yet well known: tall posters with the title on the cover and the rating in a yellow chip in the corner (yellow shows on any cover). */
@Composable
fun PosterShelf(picks: List<PickView>, open: (PickView) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val width = ((maxWidth - 14.dp) / 2.2f).coerceAtMost(190.dp)
        LazyRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            items(picks, key = { it.anilist.toString() }) { PosterCard(it, width, open) }
        }
    }
}

@Composable
private fun PosterCard(pick: PickView, width: Dp, open: (PickView) -> Unit) {
    val colors = Aki.colors
    val shape = RoundedCornerShape(Aki.thumbRadius)
    val big = LocalDensity.current.fontScale >= 1.4f
    AkiTap({ open(pick) }, Modifier.width(width), label = describe(pick)) {
        Column(Modifier.clearAndSetSemantics {}, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(Modifier.akiZoomSource().fillMaxWidth().clip(shape)) {
                AkiImage(pick.cover, Modifier.fillMaxWidth(), placeholder = 1.5f, fill = true)
                Box(Modifier.matchParentSize().background(Brush.verticalGradient(0.45f to Color.Transparent, 1f to colors.scrimBottom)))
                pick.rating?.let {
                    Box(Modifier.align(Alignment.TopEnd).padding(8.dp).background(colors.primary, CircleShape).padding(horizontal = 9.dp, vertical = 3.dp)) {
                        AkiText(it.toInt().toString(), AkiTextStyle.CaptionStrong, tone = AkiTone.OnPrimary, tabular = true)
                    }
                }
                // The title is the heavy Heading face at 15 sp, white, over the dark fade.
                BasicText(
                    pick.title, Modifier.align(Alignment.BottomStart).padding(12.dp),
                    style = akiTextStyle(AkiTextStyle.Heading, colors.onMedia).copy(fontSize = 15.sp, lineHeight = 19.sp, textAlign = TextAlign.Start),
                    maxLines = if (big) 3 else 2, overflow = TextOverflow.Ellipsis,
                )
            }
            AkiText("${kindLabel(pick.kind)} · ${Copy.Home.picksThreads(pick.mentions.toInt())}", AkiTextStyle.Caption, tone = AkiTone.Muted, lines = if (big) 2 else 1)
        }
    }
}
