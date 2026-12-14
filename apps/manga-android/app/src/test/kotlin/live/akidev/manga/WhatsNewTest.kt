package live.akidev.manga

import live.akidev.manga.whatsnew.WhatsNewDecision
import live.akidev.manga.whatsnew.WhatsNewTag
import live.akidev.manga.whatsnew.decideWhatsNew
import live.akidev.manga.whatsnew.firstStartVersion
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WhatsNewTest {
    private fun payload(version: String, new: String = """{"title": "New", "items": [{"title": "A", "body": "a"}]}""", missing: String = """{"title": "Missing", "items": [{"title": "B", "body": "b"}]}""") =
        """{"version": "$version", "new": $new, "missing": $missing}"""

    private fun decide(payload: Any?, app: String = "1.12", seen: String? = null, missingDay: String? = null, today: String = "2026-12-14") =
        decideWhatsNew(payload, app, seen, missingDay, today)

    @Test
    fun theSameVersionIsNewTheFirstTime() {
        val decision = decide(payload("1.12")) as WhatsNewDecision.New
        assertEquals("1.12", decision.version)
        assertEquals("New", decision.content.title)
        assertEquals("A", decision.content.items.single().title)
    }

    @Test
    fun newIsShownOncePerVersion() {
        assertEquals(WhatsNewDecision.None, decide(payload("1.12"), seen = "1.12"))
        assertTrue(decide(payload("1.12"), seen = "1.11") is WhatsNewDecision.New)
        // Written another way, it is still the same version.
        assertEquals(WhatsNewDecision.None, decide(payload("1.12.0"), seen = "1.12"))
    }

    @Test
    fun aNewerStoreVersionIsMissing() {
        val decision = decide(payload("1.13"), app = "1.12") as WhatsNewDecision.Missing
        assertEquals("Missing", decision.content.title)
        assertEquals("1.13", decision.version)
    }

    @Test
    fun missingIsShownOncePerDay() {
        assertEquals(WhatsNewDecision.None, decide(payload("1.13"), missingDay = "2026-12-14"))
        assertTrue(decide(payload("1.13"), missingDay = "2026-12-13") is WhatsNewDecision.Missing)
    }

    @Test
    fun aBetaNewerThanTheStoreShowsNothing() {
        assertEquals(WhatsNewDecision.None, decide(payload("1.11"), app = "1.12"))
    }

    @Test
    fun versionsAreComparedAsNumbersPartByPart() {
        // 1.12 is newer than 1.9, though "1.12" sorts before "1.9" as text.
        assertTrue(decide(payload("1.12"), app = "1.9") is WhatsNewDecision.Missing)
        assertEquals(WhatsNewDecision.None, decide(payload("1.9"), app = "1.12"))
        assertTrue(decide(payload("2.0"), app = "1.99") is WhatsNewDecision.Missing)
    }

    @Test
    fun aMissingPartOfThePayloadShowsNothingForThatKind() {
        assertEquals(WhatsNewDecision.None, decide("""{"version": "1.12", "missing": {"title": "M", "items": []}}"""))
        assertEquals(WhatsNewDecision.None, decide("""{"version": "1.13", "new": {"title": "N", "items": []}}"""))
        // A title with no items is still something to show.
        assertTrue(decide("""{"version": "1.13", "missing": {"title": "M"}}""") is WhatsNewDecision.Missing)
    }

    @Test
    fun badOrAbsentPayloadShowsNothingAndNeverThrows() {
        assertEquals(WhatsNewDecision.None, decide(null))
        assertEquals(WhatsNewDecision.None, decide("not json"))
        assertEquals(WhatsNewDecision.None, decide("[1, 2]"))
        assertEquals(WhatsNewDecision.None, decide(42))
        assertEquals(WhatsNewDecision.None, decide("""{"new": {"title": "N"}}"""))
        assertEquals(WhatsNewDecision.None, decide("""{"version": "soon", "new": {"title": "N"}}"""))
        assertEquals(WhatsNewDecision.None, decide("""{"version": "", "new": {"title": "N"}}"""))
        assertEquals(WhatsNewDecision.None, decide("""{"version": 1.12}""", app = "1.12"))
        assertEquals(WhatsNewDecision.None, decide(payload("1.12"), app = "dev"))
    }

    @Test
    fun aMapTheSdkAlreadyReadIsAccepted() {
        val map = mapOf("version" to "1.12", "new" to mapOf("title" to "N", "items" to listOf(mapOf("title" to "A", "body" to "a"))))
        assertTrue(decide(map) is WhatsNewDecision.New)
    }

    @Test
    fun longPayloadsAreCut() {
        val items = (1..20).joinToString(",") { """{"title": "${"t".repeat(200)}", "body": "${"b".repeat(1000)}"}""" }
        val decision = decide(payload("1.12", new = """{"title": "${"x".repeat(500)}", "items": [$items]}""")) as WhatsNewDecision.New
        assertEquals(8, decision.content.items.size)
        assertEquals(80, decision.content.title.length)
        assertEquals(80, decision.content.items[0].title.length)
        assertEquals(300, decision.content.items[0].body.length)
    }

    @Test
    fun itemsWithoutATitleAreDropped() {
        val decision = decide(payload("1.12", new = """{"title": "N", "items": [{"body": "x"}, {"title": "A"}, 5]}""")) as WhatsNewDecision.New
        assertEquals(listOf("A"), decision.content.items.map { it.title })
    }

    @Test
    fun aNewInstallStoresTheCurrentVersionAtTheFirstStart() {
        assertEquals("1.12", firstStartVersion(null, onboardingDone = false, appVersion = "1.12"))
        assertEquals("1.12", firstStartVersion("", onboardingDone = false, appVersion = "1.12"))
        // A person who already had the app, or who has seen a version, is left alone.
        assertNull(firstStartVersion(null, onboardingDone = true, appVersion = "1.12"))
        assertNull(firstStartVersion("1.11", onboardingDone = false, appVersion = "1.12"))
    }

    @Test
    fun aNewInstallNeverSeesNew() {
        val stored = firstStartVersion("", onboardingDone = false, appVersion = "1.12")
        assertEquals(WhatsNewDecision.None, decide(payload("1.12"), seen = stored))
    }

    private fun items(json: String) = (decide(payload("1.12", new = """{"title": "N", "items": $json}""")) as WhatsNewDecision.New).content.items

    @Test
    fun anItemMayNameOneOfTheKnownIconsAndTags() {
        val item = items("""[{"title": "A", "icon": "gear", "tag": "improved"}, {"title": "B", "icon": "sparkle", "tag": "Fixed"}, {"title": "C", "icon": "bolt", "tag": "new"}]""")
        assertEquals(listOf("settings", "sparkles", "bolt"), item.map { it.icon })
        assertEquals(listOf(WhatsNewTag.Improved, WhatsNewTag.Fixed, WhatsNewTag.New), item.map { it.tag })
    }

    @Test
    fun anUnknownOrMissingIconIsTheSparkleAndAnUnknownTagIsNone() {
        val item = items("""[{"title": "A", "icon": "rocket", "tag": "huge"}, {"title": "B"}, {"title": "C", "icon": 5, "tag": 7}, {"title": "D", "icon": "", "tag": ""}]""")
        assertEquals(listOf("sparkles", "sparkles", "sparkles", "sparkles"), item.map { it.icon })
        assertEquals(listOf(null, null, null, null), item.map { it.tag })
    }

    @Test
    fun anOldPayloadWithoutIconsOrTagsStillWorks() {
        val decision = decide(payload("1.12")) as WhatsNewDecision.New
        assertEquals("sparkles", decision.content.items.single().icon)
        assertNull(decision.content.items.single().tag)
    }
}
