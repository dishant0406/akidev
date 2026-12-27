package live.akidev.manga

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import live.akidev.manga.manga.ChapterDownloads
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.IOException

class ChapterDownloadsTest {
    private val fetched = mutableListOf<String>()
    private val ended = mutableListOf<Boolean>()
    private fun chapters(count: Int) = (1..count).map { "c$it" }

    /** Leaving a page once turned every chapter still waiting into a failure, all within a moment. */
    @Test
    fun endingTheWorkIsNotAFailureAndTheRestAreNotTried() = runBlocking {
        val downloads = ChapterDownloads({ _, _, chapter -> fetched.add(chapter); awaitCancellation() }) { ended.add(it == null) }
        val work = launch { downloads.keep("s", "a", chapters(300)) }
        yield()
        work.cancel()
        work.join()
        assertEquals(listOf("c1"), fetched)
        assertEquals(emptyList<Boolean>(), ended)
        // And they can be asked for again.
        val again = ChapterDownloads({ _, _, _ -> }) { ended.add(it == null) }
        assertEquals(0, again.keep("s", "a", chapters(3)))
        assertEquals(listOf(true, true, true), ended)
    }

    @Test
    fun aChapterAskedForTwiceIsFetchedOnce() = runBlocking {
        val gate = CompletableDeferred<Unit>()
        val downloads = ChapterDownloads({ _, _, chapter -> gate.await(); fetched.add(chapter) }) { ended.add(it == null) }
        val first = async { downloads.keep("s", "a", chapters(3)) }
        val second = async { downloads.keep("s", "a", chapters(4)) }
        yield()
        gate.complete(Unit)
        assertEquals(0, first.await() + second.await())
        assertEquals(chapters(4), fetched.sorted())
    }

    @Test
    fun oneLostChapterDoesNotStopTheOthersAndAFewInARowDo() = runBlocking {
        val oneLost = ChapterDownloads({ _, _, chapter -> if (chapter == "c2") throw IOException() }) { ended.add(it == null) }
        assertEquals(1, oneLost.keep("s", "a", chapters(4)))
        assertEquals(listOf(true, false, true, true), ended)
        ended.clear()
        val offline = ChapterDownloads({ _, _, _ -> throw IOException() }) { ended.add(it == null) }
        // The person is told about all of them, though only a few were tried.
        assertEquals(300, offline.keep("s", "a", chapters(300)))
        assertEquals(ChapterDownloads.GIVE_UP_AFTER, ended.size)
    }

    @Test
    fun deletingASeriesDropsWhatIsWaiting() = runBlocking {
        lateinit var downloads: ChapterDownloads
        downloads = ChapterDownloads({ _, _, chapter -> fetched.add(chapter); if (chapter == "c2") downloads.forget("s", "a") }) { ended.add(it == null) }
        assertEquals(0, downloads.keep("s", "a", chapters(5)))
        assertEquals(listOf("c1", "c2"), fetched)
    }
}
