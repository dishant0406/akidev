package live.akidev.manga.manga

import live.akidev.manga.analytics.*
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import live.akidev.manga.app.describe
import live.akidev.manga.design.AkiChoice
import live.akidev.manga.design.Copy
import uniffi.akimanga.Card
import uniffi.akimanga.Engine
import uniffi.akimanga.PickGenreView
import uniffi.akimanga.PickMatchView
import uniffi.akimanga.PickListView
import uniffi.akimanga.PickView
import uniffi.akimanga.PicksView
import uniffi.akimanga.SourceInfo

private const val THREE_DAYS_MS = 3L * 24 * 3600 * 1000

/** The lists of titles people talk about, and which pill is chosen: the id of one list (`new`, `now`, `week`, `gems`) or of one genre. */
class PicksModel {
    var picks by mutableStateOf<PicksView?>(null)
        private set
    var failed by mutableStateOf(false)
        private set
    /** The genres that have a list of their own, in the order to show them. Empty until the index is kept or fetched. */
    var genres by mutableStateOf<List<PickGenreView>>(emptyList())
        private set
    /** The list of each genre that was opened, by genre id. */
    var genreLists by mutableStateOf<Map<String, PickListView>>(emptyMap())
        private set
    /** The chosen genre's list could not load and none is kept. */
    var genreFailed by mutableStateOf(false)
        private set
    /** What the page shows: the id of one list or of one genre. Empty until the lists are in. */
    var place by mutableStateOf("")
        private set

    /** A pill is tapped. */
    fun choose(id: String) {
        if (id == place) return
        place = id
        genreFailed = false
        if (isGenre) Events.pickGenreChosen(AnalyticsPickGenre.entries.firstOrNull { it.value == id.replace('-', '_') } ?: AnalyticsPickGenre.Other)
        else AnalyticsPickList.entries.firstOrNull { it.value == id }?.let { Events.pickListChosen(it) }
    }

    /**
     * Shows what is kept at once, then asks the network. A failed check is silent when something is already shown.
     * `force`: a pull to refresh, which asks the network even when the last check was a minute ago.
     */
    suspend fun load(engine: Engine, force: Boolean = false) {
        if (picks == null) {
            failed = false
            picks = withContext(Dispatchers.IO) { engine.picksKept() }
            genres = withContext(Dispatchers.IO) { engine.pickGenresKept() }
            settle()
        }
        try {
            val fresh = engine.picksRefresh(force)
            // Only a newer file changes the screen, so a check that finds the same file does not move anything.
            if (picks == null || fresh?.generatedMs != picks?.generatedMs) picks = fresh
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: Exception) {
        }
        failed = picks == null
        try {
            val fresh = engine.pickGenresRefresh(force)
            if (fresh != genres) genres = fresh
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: Exception) {
        }
        settle()
        if (isGenre) loadGenre(engine, force)
        if (force) Events.picksRefreshed(!failed)
    }

    /** The list of the chosen genre: the kept copy first, then the network. */
    suspend fun loadGenre(engine: Engine, force: Boolean = false) {
        val id = place
        if (!isGenre) return
        genreFailed = false
        if (genreLists[id] == null) withContext(Dispatchers.IO) { engine.pickGenreKept(id) }?.let { genreLists = genreLists + (id to it) }
        try {
            val fresh = engine.pickGenreRefresh(id, force)
            if (fresh != null && fresh != genreLists[id]) genreLists = genreLists + (id to fresh)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: Exception) {
        }
        genreFailed = genreLists[id] == null && place == id
    }

    /** The first list is chosen until a pill is tapped, and again when the chosen list is gone (the file dropped it). */
    private fun settle() {
        if (places.none { it.id == place }) place = places.firstOrNull()?.id ?: ""
    }

    val isGenre: Boolean get() = genres.any { it.id == place }

    /** The list on the page, once there is one: one of the four, or the chosen genre's. */
    val current: PickListView? get() = if (isGenre) genreLists[place] else shown.firstOrNull { it.id == place }

    val genreTitle: String get() = genres.firstOrNull { it.id == place }?.title ?: place

    /** The pills of the one row: each list, then each genre. */
    val places: List<AkiChoice<String>>
        get() = shown.map { AkiChoice(it.id, pickTabName(it.id, it.title)) } + genres.map { AkiChoice(it.id, it.title) }

    /** The one quiet line under the pills: what this list is. A genre needs none, its pill says it. */
    val hint: String? get() = if (isGenre) null else pickListHint(place)

    /** The lists to show. When the job has not run for three days, "being read right now" is no longer true, so it is left out. */
    private val shown: List<PickListView>
        get() {
            val view = picks ?: return emptyList()
            val stale = view.generatedMs > 0 && System.currentTimeMillis() - view.generatedMs > THREE_DAYS_MS
            return view.lists.filter { !(stale && it.id == "now") && it.picks.isNotEmpty() }
        }
}

/** The short name of a list on its pill. A list this app does not know keeps the title the file gives it. */
private fun pickTabName(id: String, title: String) = when (id) {
    "new" -> Copy.Home.picksTabNew
    "now" -> Copy.Home.picksTabNow
    "week" -> Copy.Home.picksTabWeek
    "gems" -> Copy.Home.picksTabGems
    else -> title
}

private fun pickListHint(id: String) = when (id) {
    "new" -> Copy.Home.picksHintNew
    "now" -> Copy.Home.picksHintNow
    "week" -> Copy.Home.picksHintWeek
    "gems" -> Copy.Home.picksHintGems
    else -> null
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
