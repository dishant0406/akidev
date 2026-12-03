package live.akidev.manga.design

import android.os.SystemClock
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned

/** Where the last card was pressed, so the screen it opens can zoom out of it. */
object AkiZoom {
    private var bounds: Rect? = null
    private var at = 0L

    fun pressed(rect: Rect) {
        bounds = rect
        at = SystemClock.uptimeMillis()
    }

    /** The card pressed a moment ago, once: null when the screen was opened some other way. */
    fun take(): Rect? {
        val rect = bounds.takeIf { SystemClock.uptimeMillis() - at < 2000 }
        bounds = null
        return rect
    }
}

/** Marks a cover as the place a series zooms out of. The tap itself is handled by whatever wraps the card. */
@Composable
fun Modifier.akiZoomSource(): Modifier {
    val place = remember { arrayOfNulls<LayoutCoordinates>(1) }
    return this
        .onGloballyPositioned { place[0] = it }
        .pointerInput(Unit) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    if (event.type == PointerEventType.Press) place[0]?.takeIf { it.isAttached }?.let { AkiZoom.pressed(it.boundsInRoot()) }
                }
            }
        }
}
