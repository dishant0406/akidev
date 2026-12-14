package live.akidev.manga.design

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** An icon in a round tile: soft yellow for a row, or the accent itself (`badge`) for the one big mark at the top of a sheet. */
@Composable
fun AkiIconTile(icon: String, modifier: Modifier = Modifier, size: Dp = 44.dp, badge: Boolean = false) {
    Box(modifier.size(size).background(if (badge) Aki.colors.primary else Aki.colors.accent, CircleShape), contentAlignment = Alignment.Center) {
        AkiIcon(icon, size = size * 0.46f, tone = if (badge) AkiTone.OnPrimary else AkiTone.Text)
    }
}
