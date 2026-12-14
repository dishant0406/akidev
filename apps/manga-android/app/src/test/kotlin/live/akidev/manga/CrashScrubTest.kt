package live.akidev.manga

import live.akidev.manga.analytics.withoutCrashMessages
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CrashScrubTest {
    private fun report(vararg errors: Map<String, Any>): Map<String, Any> =
        mapOf("\$exception_list" to errors.toList(), "\$exception_level" to "fatal", "app" to "manga")

    private fun errors(clean: Map<String, Any>) = (clean["\$exception_list"] as List<*>).map { it as Map<*, *> }

    @Test
    fun theMessageIsDroppedAndTheTypeAndPlaceStay() {
        val error = mapOf(
            "type" to "MangaException\$Source",
            "value" to "could not open https://example.org/series/1",
            "module" to "uniffi.akimanga",
            "stacktrace" to mapOf("frames" to listOf(mapOf("function" to "open"))),
        )
        val kept = errors(withoutCrashMessages(report(error))).single()
        assertFalse(kept.containsKey("value"))
        assertEquals("MangaException\$Source", kept["type"])
        assertEquals("uniffi.akimanga", kept["module"])
        assertTrue(kept.containsKey("stacktrace"))
    }

    @Test
    fun everyErrorInAChainLosesItsMessage() {
        val chain = report(mapOf("type" to "A", "value" to "one"), mapOf("type" to "B", "value" to "two"))
        val kept = errors(withoutCrashMessages(chain))
        assertEquals(listOf("A", "B"), kept.map { it["type"] })
        assertTrue(kept.none { it.containsKey("value") })
    }

    @Test
    fun otherPropertiesStayAndAReportWithoutAnErrorListIsUnchanged() {
        assertEquals("fatal", withoutCrashMessages(report(mapOf("type" to "A", "value" to "x")))["\$exception_level"])
        val plain = mapOf<String, Any>("app" to "manga", "count" to 3)
        assertEquals(plain, withoutCrashMessages(plain))
    }
}
