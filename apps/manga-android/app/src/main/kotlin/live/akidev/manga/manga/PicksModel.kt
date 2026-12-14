package live.akidev.manga.manga

import live.akidev.manga.analytics.*
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import live.akidev.manga.app.describe
import live.akidev.manga.design.Copy
import uniffi.akimanga.Card
import uniffi.akimanga.Engine
import uniffi.akimanga.PickMatchView
import uniffi.akimanga.PickListView
import uniffi.akimanga.PickView
import uniffi.akimanga.PicksView
import uniffi.akimanga.SourceInfo

private const val THREE_DAYS_MS = 3L * 24 * 3600 * 1000
private val KINDS = listOf("manhwa", "manga", "manhua")

/** The lists of titles people talk about, and which kind of series is chosen (null: all). */
class PicksModel {
    var picks by mutableStateOf<PicksView?>(null)
        private set
    var loading by mutableStateOf(false)
        private set
    var failed by mutableStateOf(false)
        private set
    var kind by mutableStateOf<String?>(null)
        private set

    fun filter(chosen: String?) {
        kind = chosen
        Events.picksKindFiltered(AnalyticsPickKindFilter.entries.firstOrNull { it.value == chosen } ?: AnalyticsPickKindFilter.All)
    }

    /** `force`: a pull to refresh, which asks the network even when a recent copy is kept. */
    suspend fun load(engine: Engine, force: Boolean = false) {
        loading = true
        failed = false
        var ok = true
        try {
            picks = engine.picks(force)
        } catch (failure: Exception) {
            ok = false
            if (picks == null) failed = true
        }
        loading = false
        if (force) Events.picksRefreshed(ok, cached = picks?.offline == true)
    }

    /** The kinds that have at least one pick, so a pill with nothing behind it is not shown. */
    val kinds: List<String>
        get() = KINDS.filter { kind -> picks?.lists.orEmpty().any { list -> list.picks.any { it.kind == kind } } }

    /** The lists to show for the chosen kind. When the job has not run for three days, "being read right now" is no longer true, so it is left out. */
    fun lists(nowMs: Long): List<PickListView> {
        val view = picks ?: return emptyList()
        val stale = view.generatedMs > 0 && nowMs - view.generatedMs > THREE_DAYS_MS
        return view.lists
            .filter { !(stale && it.id == "now") }
            .map { list -> PickListView(list.id, list.title, list.picks.filter { kind == null || it.kind == kind }) }
            .filter { it.picks.isNotEmpty() }
    }
}

/** One result of a source: its card, and how it matches the pick. */
class SourceMatch(val card: Card, val match: PickMatchView)

/** The result of one source. */
sealed interface Answer {
    object Waiting : Answer
    class Matches(val found: List<SourceMatch>) : Answer
    class Failed(val message: String) : Answer
}

/** A source that has the title: its matches, the best first. */
class ReadRow(val source: SourceInfo, val found: List<SourceMatch>) {
    val best get() = found.first()
}

private const val SOURCE_TIMEOUT_MS = 10_000L
private const val HOLD_MS = 1_000L
private const val LOCK_MS = 6_000L
private const val MATCHES_PER_SOURCE = 3

/**
 * Searches every source the person installed for one pick, all at once. The rows that are found are shown together after one second,
 * then added at the bottom as they arrive, so a row on the screen never moves. The main action locks to one row and does not change again.
 */
class PickSearch(installed: List<SourceInfo>) {
    val sources = installed.filter { it.canSearch }
    val cannotSearch = installed.size - sources.size
    var answers by mutableStateOf(sources.associate { it.id to Answer.Waiting as Answer })
        private set
    var rows by mutableStateOf(emptyList<ReadRow>())
        private set
    var chosen by mutableStateOf<ReadRow?>(null)
        private set
    var running by mutableStateOf(sources.isNotEmpty())
        private set
    private val held = mutableListOf<ReadRow>()
    private var shown = false

    val answered get() = answers.values.count { it !is Answer.Waiting }
    val failed get() = sources.mapNotNull { source -> (answers[source.id] as? Answer.Failed)?.let { source to it.message } }
    val foundCount get() = answers.values.count { it is Answer.Matches && it.found.isNotEmpty() }
    val missing get() = sources.filter { (answers[it.id] as? Answer.Matches)?.found?.isEmpty() == true }

    suspend fun run(engine: Engine, pick: PickView) = ask(engine, pick, sources)

    /** Asks again only the sources that gave no answer. */
    suspend fun retry(engine: Engine, pick: PickView) = ask(engine, pick, failed.map { it.first })

    private suspend fun ask(engine: Engine, pick: PickView, targets: List<SourceInfo>) {
        if (targets.isEmpty()) return
        running = true
        answers = answers + targets.associate { it.id to Answer.Waiting }
        coroutineScope {
            val show = launch { delay(HOLD_MS); show() }
            val lock = launch { delay(LOCK_MS); settle(final = true) }
            targets.map { source -> async { arrive(source, answer(engine, source, pick)) } }.awaitAll()
            show.cancel()
            lock.cancel()
        }
        show()
        settle(final = true)
        running = false
    }

    private suspend fun answer(engine: Engine, source: SourceInfo, pick: PickView): Answer = try {
        Answer.Matches(withTimeout(SOURCE_TIMEOUT_MS) { find(engine, source, pick) })
    } catch (timeout: TimeoutCancellationException) {
        Answer.Failed(Copy.Home.picksNoAnswer)
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (failure: Exception) {
        Answer.Failed(describe(failure).message)
    }

    /** Searches by the title, then by the first two other names when nothing matched (a site may spell it another way). */
    private suspend fun find(engine: Engine, source: SourceInfo, pick: PickView): List<SourceMatch> {
        val wanted = listOf(pick.title) + pick.names
        for (term in wanted.take(3)) {
            val found = engine.search(source.id, term, 1u, emptyList()).items
                .mapNotNull { card -> engine.pickMatch(wanted, card.title)?.let { SourceMatch(card, it) } }
                .sortedByDescending { it.match.exact }
                .take(MATCHES_PER_SOURCE)
            if (found.isNotEmpty()) return found
        }
        return emptyList()
    }

    private fun arrive(source: SourceInfo, answer: Answer) {
        answers = answers + (source.id to answer)
        val matches = (answer as? Answer.Matches)?.found?.takeIf { it.isNotEmpty() }
        if (matches != null) {
            val row = ReadRow(source, matches)
            if (shown) rows = rows + row else held += row
        }
        settle(final = false)
    }

    /** The first found rows appear together, in the person's source order. */
    private fun show() {
        rows = rows + inOrder(held)
        held.clear()
        shown = true
        settle(final = false)
    }

    /**
     * Locks the main action once the best exact title so far has no higher source still searching.
     * A source that finished with nothing does not hold the lock. A close title counts only at the end
     * (all sources answered, or the time cap), and only when there is no exact one.
     */
    private fun settle(final: Boolean) {
        if (chosen != null) return
        val all = inOrder(rows + held)
        val exact = all.firstOrNull { it.best.match.exact }
        if (exact != null && (final || (shown && noneAboveSearching(exact)))) chosen = exact
        else if (final) chosen = all.firstOrNull()
    }

    private fun noneAboveSearching(row: ReadRow): Boolean {
        val rank = sources.indexOfFirst { it.id == row.source.id }
        return sources.take(rank).none { answers[it.id] is Answer.Waiting }
    }

    private fun inOrder(list: List<ReadRow>) = list.sortedBy { row -> sources.indexOfFirst { it.id == row.source.id } }
}
