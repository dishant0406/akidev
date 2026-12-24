package live.akidev.manga

import live.akidev.manga.design.canFade
import live.akidev.manga.design.decodedSize
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The size a picture is decoded at: Android ends the app when a picture over 100 MB is drawn, or a layer is taller than the graphics chip allows. */
class PictureSizeTest {
    private fun bytes(size: Pair<Int, Int>) = size.first.toLong() * size.second * 4

    @Test
    fun aPageIsNoWiderThanItIsShown() {
        assertEquals(1080 to 1620, decodedSize(2160, 3240, 1080))
        assertEquals(800 to 1200, decodedSize(800, 1200, 1080))
        assertEquals(800 to 1200, decodedSize(800, 1200, 0))
        // A long strip at the width of a phone is still under the limit, so it stays sharp.
        assertEquals(1080 to 20_000, decodedSize(1080, 20_000, 1080))
    }

    @Test
    fun aVeryLongPageIsMadeSmallEnoughToDrawAndKeepsItsShape() {
        for ((width, height, widthPx) in listOf(Triple(1080, 40_000, 1080), Triple(1600, 20_000, 3240), Triple(2160, 16_000, 2160), Triple(800, 65_535, 1080))) {
            val size = decodedSize(width, height, widthPx)
            assertTrue("$size", bytes(size) <= 100L * 1024 * 1024)
            assertTrue("$size", bytes(size) > 99L * 1024 * 1024)
            assertEquals(height.toDouble() / width, size.second.toDouble() / size.first, 0.1)
        }
    }

    @Test
    fun aPageNearTheTallestLayerDoesNotFade() {
        // The page from the crash reports: 1,080 px wide, a little under 16,384 px tall.
        assertFalse(canFade(1080, 16_350, 1080))
        // What counts is how tall it is shown, not how tall it was decoded.
        assertFalse(canFade(540, 8_175, 1080))
        assertTrue(canFade(1080, 1620, 1080))
        assertTrue(canFade(1080, 1620, 0))
    }
}
