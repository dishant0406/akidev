package live.akidev.manga.manga

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import live.akidev.manga.design.*
import uniffi.akimanga.PickView

/** What a screen reader says for a row: the place, the title, the kind, the threads and where they are. */
private fun describe(rank: Int, pick: PickView) = listOfNotNull(
    Copy.Ui.numberRank(rank),
    pick.title,
    kindLabel(pick.kind),
    Copy.Home.picksThreads(pick.mentions.toInt()),
    pick.from.takeIf { it.isNotBlank() },
).joinToString(", ")

/** The pills: each list, then each genre, in glass, the chosen one yellow. One row that scrolls sideways, so a big font makes a pill wider and never cuts a word. */
@Composable
fun GenrePills(items: List<AkiChoice<String>>, selection: String, onSelect: (String) -> Unit) {
    val haptic = LocalHapticFeedback.current
    LazyRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        items(items, key = { it.id }) { item ->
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

/**
 * One title of a list: the place, a cover, the title and one quiet line. It sits flat on the page with a hairline above it, with no card around it.
 * With a big font the place goes, so the words have the room, and the quiet line may use two lines.
 */
@Composable
fun PickRow(rank: Int, pick: PickView, divider: Boolean, open: (PickView) -> Unit) {
    val big = LocalDensity.current.fontScale >= 1.4f
    Column(Modifier.fillMaxWidth()) {
        if (divider) Box(Modifier.fillMaxWidth().padding(start = if (big) 0.dp else 42.dp).height(1.dp).background(Aki.colors.secondary))
        AkiTap({ open(pick) }, Modifier.fillMaxWidth(), squeeze = 0.98f, label = describe(rank, pick)) {
            Row(Modifier.clearAndSetSemantics {}.padding(vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                if (!big) {
                    BasicText("$rank", Modifier.width(28.dp), style = akiTextStyle(AkiTextStyle.Numeral, Aki.colors.textMuted, tabular = true).copy(fontSize = 20.sp, letterSpacing = 0.sp), maxLines = 1)
                }
                AkiImage(pick.cover, Modifier.akiZoomSource().width(72.dp).clip(RoundedCornerShape(Aki.thumbRadius)), placeholder = 1.5f, fill = true)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    AkiText(pick.title, AkiTextStyle.BodyStrong, lines = 3)
                    if (big) {
                        AkiText(kindLabel(pick.kind), AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 1)
                        AkiText(Copy.Home.picksThreads(pick.mentions.toInt()), AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 1)
                    } else {
                        AkiText("${kindLabel(pick.kind)} · ${Copy.Home.picksThreads(pick.mentions.toInt())}", AkiTextStyle.Caption, tone = AkiTone.Muted, lines = 1)
                    }
                }
            }
        }
    }
}
