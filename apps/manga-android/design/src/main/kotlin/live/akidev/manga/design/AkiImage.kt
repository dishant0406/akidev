package live.akidev.manga.design

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics

/**
 * A picture from an address, with the headers its source needs, decoded at the size it is shown. Until it arrives (and for ever when
 * there is no address) it is a quiet block of `placeholder` times its width in height; `free` fills whatever space it is given, and
 * `fill` keeps the block's shape and crops the picture to it. `onAspect` is told width over height once known (the reader needs it to
 * restore a position).
 */
@Composable
fun AkiImage(
    url: String?,
    modifier: Modifier = Modifier,
    headers: Map<String, String> = emptyMap(),
    placeholder: Float = 1.5f,
    fill: Boolean = false,
    free: Boolean = false,
    onAspect: ((Float) -> Unit)? = null,
    /** Told whether the picture arrived or failed (the reader counts these). */
    onResult: ((Boolean) -> Unit)? = null,
    /** A reader page: a placeholder with its number and a way to retry, instead of the plain block. */
    pageNumber: Int? = null,
    /** What a screen reader says about the picture. Leave it null when the title is written next to it: then the picture is decoration. */
    description: String? = null,
) {
    var widthPx by remember { mutableStateOf(0) }
    var failed by remember { mutableStateOf(false) }
    var attempt by remember { mutableStateOf(0) }
    var loaded by remember(url) { mutableStateOf<android.graphics.Bitmap?>(null) }
    // What is already in memory shows in the first frame; the effect below only fetches what is not.
    val bitmap = loaded ?: url?.let { AkiImageLoader.cached(it, widthPx) }

    LaunchedEffect(url, attempt, widthPx) {
        if (url == null || widthPx == 0) return@LaunchedEffect
        failed = false
        val found = AkiImageLoader.cached(url, widthPx) ?: AkiImageLoader.image(url, headers, widthPx)
        if (found == null) {
            failed = true
            onResult?.invoke(false)
        } else {
            loaded = found
            onAspect?.invoke(found.width.toFloat() / found.height)
            onResult?.invoke(true)
        }
    }

    val shape = when {
        free -> Modifier
        fill -> Modifier.aspectRatio(1f / placeholder)
        bitmap != null -> Modifier.aspectRatio(bitmap.width.toFloat() / bitmap.height)
        else -> Modifier.aspectRatio(1f / placeholder)
    }
    val named = if (description != null) Modifier.semantics { contentDescription = description; role = Role.Image } else Modifier
    Box(modifier.then(shape).then(named).clipToBounds().onSizeChanged { widthPx = it.width }.background(Aki.colors.secondary), contentAlignment = Alignment.Center) {
        if (pageNumber != null && bitmap == null) AkiPagePlaceholder(pageNumber + 1, failed) { attempt += 1 }
        // A long page appears at once: fading it would need a layer as tall as the page, which some phones cannot make.
        val fades = bitmap == null || fill || free || canFade(bitmap.width, bitmap.height, widthPx)
        Crossfade(bitmap, animationSpec = if (fades) tween() else snap(), label = "picture") { shown ->
            if (shown != null) {
                Image(shown.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = if (fill || free) ContentScale.Crop else ContentScale.FillWidth)
            } else if (failed && pageNumber == null) {
                AkiIcon("image", tone = AkiTone.Muted)
            }
        }
    }
}
