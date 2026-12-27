package live.akidev.manga.manga

import kotlinx.coroutines.CancellationException

/**
 * Keeps the chapters a person asks for on the phone, one after another. It belongs to the app and not to a series page, so leaving the
 * page does not end it, and a chapter asked for twice is fetched once. Everything here runs on the main thread; [fetch] does its own work
 * elsewhere. [ended] is told how each one went: null when it is kept.
 */
class ChapterDownloads(private val fetch: suspend (source: String, series: String, chapter: String) -> Unit, private val ended: (failure: Exception?) -> Unit) {
    private data class Asked(val source: String, val series: String, val chapter: String)

    /** Waiting or on their way. */
    private val asked = mutableSetOf<Asked>()

    /**
     * Fetches the chapters in this order and returns how many could not be kept. After a few failures in a row the rest are not asked for:
     * the network or the site is not answering, and a long list would only knock on the door hundreds of times.
     */
    suspend fun keep(source: String, series: String, chapters: List<String>): Int {
        val mine = chapters.map { Asked(source, series, it) }.filter { asked.add(it) }
        var lost = 0
        var inARow = 0
        try {
            for (item in mine) {
                if (item !in asked) continue
                if (inARow == GIVE_UP_AFTER) {
                    lost++
                    continue
                }
                val failure = try {
                    fetch(item.source, item.series, item.chapter)
                    null
                } catch (stopped: CancellationException) {
                    // Not a failure: the work itself was ended, so there is nothing to go on with.
                    throw stopped
                } catch (failure: Exception) {
                    failure
                }
                asked.remove(item)
                if (failure == null) inARow = 0 else { lost++; inARow++ }
                ended(failure)
            }
        } finally {
            asked.removeAll(mine.toSet())
        }
        return lost
    }

    /** Drops what is still waiting for a series (its data is being deleted). */
    fun forget(source: String, series: String) {
        asked.removeAll { it.source == source && it.series == series }
    }

    companion object {
        const val GIVE_UP_AFTER = 5
    }
}
