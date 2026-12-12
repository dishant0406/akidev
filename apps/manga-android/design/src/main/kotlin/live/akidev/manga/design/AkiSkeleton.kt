package live.akidev.manga.design

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp

/** True inside a skeleton: `AkiText` then draws a grey bar the size its words would take, and no words. */
internal val LocalSkeleton = compositionLocalOf { false }

/**
 * What stands in for a feed or a list while it loads. It is the real row or card, drawn with made-up words and no picture,
 * so the words become grey bars and the picture a grey block. The real view sets every size, so nothing moves when the data
 * comes. It takes no taps, a screen reader says only "Loading", and it fades in and out (still when motion is reduced).
 */
@Composable
private fun Skeleton(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val fade by rememberInfiniteTransition(label = "skeleton").animateFloat(1f, 0.5f, infiniteRepeatable(tween(900), RepeatMode.Reverse), label = "fade")
    CompositionLocalProvider(LocalSkeleton provides true) {
        Column(modifier.alpha(if (akiReduceMotion()) 1f else fade).clearAndSetSemantics { contentDescription = Copy.Ui.loading }) { content() }
    }
}

/** A list of cards (chapters, a catalogue, search answers) before its rows arrive. */
@Composable
fun AkiListSkeleton(rows: Int = 3, modifier: Modifier = Modifier) {
    Skeleton(modifier.fillMaxWidth()) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            repeat(rows) { AkiListCard(null, "Author name", "A title of a book", badges = listOf("12 Mar 2024")) }
        }
    }
}

/** The home feed before its first answer: the leading picture and two shelves. `ranked` is a source's own feed, whose first shelf is the Top 10. */
@Composable
fun AkiFeedSkeleton(ranked: Boolean = false, modifier: Modifier = Modifier) {
    Skeleton(modifier.fillMaxWidth()) {
        // The spacing of the column the feed sits in on Home.
        Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
            Column(Modifier.fillMaxWidth().height(AkiBillboardHeight).clip(RoundedCornerShape(Aki.cardRadius)).background(Aki.colors.secondary)) {}
            Shelf("Top ten", ranked)
            Shelf("New releases", false)
        }
    }
}

@Composable
private fun Shelf(title: String, ranked: Boolean) {
    AkiShelf(title, subtitle = if (ranked) "Source name" else null) {
        items(4) { index ->
            AkiPoster("A title of a series", null, caption = "12 chapters", rank = if (ranked) index + 1 else null, width = if (ranked) 116.dp else 128.dp)
        }
    }
}
