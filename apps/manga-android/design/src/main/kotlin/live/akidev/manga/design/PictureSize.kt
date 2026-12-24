package live.akidev.manga.design

import kotlin.math.sqrt

/** Android ends the app when it is asked to draw a picture bigger than this. It is the lowest limit of any version the app runs on. */
private const val DRAW_LIMIT = 100L * 1024 * 1024
private const val BYTES_PER_PIXEL = 4

/** The tallest picture that fades in. A fade draws through a layer of the picture's height, and near 16,384 px the graphics chip has none. */
private const val FADE_LIMIT = 8_000

/**
 * The size to decode a picture at: no wider than it will be shown, and small enough to be drawn. Only a very long page is held back by
 * the second rule (at 1,080 px wide, one of over 24,000 px), and it keeps its shape.
 */
fun decodedSize(width: Int, height: Int, widthPx: Int): Pair<Int, Int> {
    val fit = if (widthPx in 1..<width) widthPx.toDouble() / width else 1.0
    val pixels = width * fit * height * fit
    val scale = if (pixels * BYTES_PER_PIXEL > DRAW_LIMIT) fit * sqrt(DRAW_LIMIT / BYTES_PER_PIXEL / pixels) else fit
    return (width * scale).toInt().coerceAtLeast(1) to (height * scale).toInt().coerceAtLeast(1)
}

/** Whether a picture shown at its own shape, `widthPx` wide, is short enough to fade in. */
fun canFade(width: Int, height: Int, widthPx: Int) = height.toLong() * widthPx <= FADE_LIMIT.toLong() * width
