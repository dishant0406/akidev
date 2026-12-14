package live.akidev.manga.manga

import live.akidev.manga.analytics.*
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import live.akidev.manga.app.Problem
import live.akidev.manga.app.describe
import uniffi.akimanga.Card
import uniffi.akimanga.CardPage
import uniffi.akimanga.Choice
import uniffi.akimanga.Engine
import uniffi.akimanga.SourceInfo

/** The titles of one source, paged: its popular list, or the answers to a search. */
class BrowseModel {
    var items by mutableStateOf(emptyList<Card>())
        private set
    var hasNext by mutableStateOf(false)
        private set
    var loading by mutableStateOf(false)
        private set
    var error by mutableStateOf<Problem?>(null)
        private set
    private var page = 0
    private var key = ""

    suspend fun load(engine: Engine, report: (String, Throwable?) -> Unit, source: SourceInfo, term: String, choices: List<Choice> = emptyList(), reset: Boolean, force: Boolean = false) {
        val newKey = "${source.id}|$term|${choices.joinToString { "${it.id}=${it.value}" }}"
        if (reset || newKey != key) {
            items = emptyList()
            page = 0
            hasNext = false
            key = newKey
            error = null
        }
        if (loading) return
        loading = true
        val started = System.currentTimeMillis()
        try {
            // The first page of Popular and Latest shows at once from the last time, while the fresh one is fetched.
            if (page == 0 && items.isEmpty() && term.isEmpty() && choices.isEmpty() && source.canPopular) {
                // A listing kept in the last ten minutes is all there is to show: the site is not asked again, unless the person pulled to refresh.
                val fresh = if (force) null else withContext(Dispatchers.IO) { engine.freshListing(source.id, false) }
                if (fresh != null) {
                    items = fresh.items
                    hasNext = fresh.hasNext
                    page = 1
                    report(source.id, null)
                    return
                }
                withContext(Dispatchers.IO) { engine.rememberedListing(source.id, false) }?.let { kept ->
                    items = kept.items
                    hasNext = kept.hasNext
                }
            }
            val next = page + 1
            val result: CardPage = when {
                term.isNotEmpty() || choices.isNotEmpty() -> engine.search(source.id, term, next.toUInt(), choices)
                source.canPopular -> engine.popular(source.id, next.toUInt())
                // No popular list: fall back to the newest titles so the feed is not empty.
                source.canLatest -> engine.latest(source.id, next.toUInt())
                else -> {
                    items = emptyList()
                    hasNext = false
                    return
                }
            }
            if (key != newKey) return
            report(source.id, null)
            page = next
            items = if (next == 1) result.items else items + result.items.filter { card -> items.none { it.id == card.id } }
            hasNext = result.hasNext
            if (term.isNotEmpty() && next == 1) {
                Events.searchDone(AnalyticsSearchScope.Source, result.items.size, (System.currentTimeMillis() - started).toInt())
            }
        } catch (failure: Exception) {
            if (key != newKey) return
            report(source.id, failure)
            error = describe(failure)
        } finally {
            loading = false
        }
    }
}
