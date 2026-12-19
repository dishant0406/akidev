import AkiAnalytics
import AkiManga
import SwiftUI

/// Where a screen goes to see what people talk about (a pushed value, so the screen can zoom out of the button).
struct PicksRoute: Hashable {}

/// One title of the picks, opened. `origin` names the card it zoomed out of; it is not part of which title this is.
struct PickRoute: Hashable {
    let pick: PickView
    var origin = ""
    /// Which list it was in and its place there (1 is the top), for the reports.
    var list = ""
    var rank = 1

    static func == (a: PickRoute, b: PickRoute) -> Bool { a.pick.anilist == b.pick.anilist }
    func hash(into hasher: inout Hasher) { hasher.combine(pick.anilist) }
}

/// The lists of titles people talk about, from the engine (which keeps the last good copy and checks the signature).
/// A screen opens with the kept copy at once, then asks the network in the background and swaps in what is newer.
@MainActor @Observable
final class PicksModel {
    private(set) var view: PicksView?
    private(set) var failed = false
    /// The genres that have a list of their own, in the order to show them. Empty until the index is kept or fetched.
    private(set) var genres: [PickGenreView] = []
    /// The list of each genre that was opened, by genre id.
    private(set) var genreLists: [String: PickListView] = [:]
    /// The genre list that could not load and has no kept copy.
    private(set) var genreFailed = false
    /// What the page shows: the id of one list (`new`, `now`, `week`, `gems`) or of one genre. Empty until the lists are in.
    private(set) var place = ""
    private static let threeDays: Int64 = 3 * 24 * 3_600_000

    /// Shows what is kept at once, then asks the network. A failed check is silent when something is already shown.
    /// `force`: a pull to refresh, which asks the network even when the last check was a minute ago.
    func load(_ engine: Engine, force: Bool = false) async {
        if view == nil {
            view = try? engine.picksKept()
            genres = (try? engine.pickGenresKept()) ?? []
            settle()
        }
        do {
            let fresh = try await engine.picksRefresh(force: force)
            // Only a newer file changes the screen, so a check that finds the same file does not move anything.
            if fresh?.generatedMs != view?.generatedMs || view == nil { view = fresh }
        } catch {}
        failed = view == nil
        if let fresh = try? await engine.pickGenresRefresh(force: force), fresh != genres { genres = fresh }
        settle()
        if isGenre { await loadGenre(engine, force: force) }
        if force { Events.picksRefreshed(ok: !failed) }
    }

    /// The list of the chosen genre: the kept copy first, then the network.
    func loadGenre(_ engine: Engine, force: Bool = false) async {
        let id = place
        guard isGenre else { return }
        genreFailed = false
        if genreLists[id] == nil { genreLists[id] = try? engine.pickGenreKept(id: id) }
        do {
            if let fresh = try await engine.pickGenreRefresh(id: id, force: force), fresh != genreLists[id] { genreLists[id] = fresh }
        } catch {}
        genreFailed = genreLists[id] == nil && place == id
    }

    /// A pill is tapped.
    func choose(_ id: String) {
        guard id != place else { return }
        place = id
        genreFailed = false
        if isGenre {
            Events.pickGenreChosen(genre: AnalyticsPickGenre(rawValue: id.replacingOccurrences(of: "-", with: "_")) ?? .other)
        } else if let list = AnalyticsPickList(rawValue: id) {
            Events.pickListChosen(list: list)
        }
    }

    /// The first list is chosen until a pill is tapped, and again when the chosen list is gone (the file dropped it).
    private func settle() {
        if !places.contains(where: { $0.id == place }) { place = places.first?.id ?? "" }
    }

    var isGenre: Bool { genres.contains { $0.id == place } }

    /// The list on the page, once there is one: one of the four, or the chosen genre's.
    var current: PickListView? { isGenre ? genreLists[place] : shown.first { $0.id == place } }

    /// The pills of the one row: each list, then each genre.
    var places: [(id: String, title: String)] {
        shown.map { ($0.id, pickTabName($0.id, $0.title)) } + genres.map { ($0.id, $0.title) }
    }

    var genreTitle: String { genres.first { $0.id == place }?.title ?? place.capitalized }

    /// The one quiet line under the pills: what this list is. A genre needs none, its pill says it.
    var hint: String? { isGenre ? nil : pickListHint(place) }

    /// Older than three days means the daily job stopped: "being read right now" is no longer true, so it is left out.
    private var stale: Bool {
        guard let view, view.generatedMs > 0 else { return false }
        return Int64(Date().timeIntervalSince1970 * 1000) - view.generatedMs > Self.threeDays
    }

    private var lists: [PickListView] {
        (view?.lists ?? []).filter { !($0.id == "now" && stale) }
    }

    /// The lists, without the empty ones.
    var shown: [PickListView] { lists.filter { !$0.picks.isEmpty } }

    var updated: String? {
        guard let view, view.generatedMs > 0 else { return nil }
        let ago = RelativeDateTimeFormatter().localizedString(for: Date(timeIntervalSince1970: Double(view.generatedMs) / 1000), relativeTo: .now)
        return Copy.Home.picksUpdated(ago)
    }
}

/// The short name of a list on its pill. A list this app does not know keeps the title the file gives it.
func pickTabName(_ id: String, _ title: String) -> String {
    switch id {
    case "new": Copy.Home.picksTabNew
    case "now": Copy.Home.picksTabNow
    case "week": Copy.Home.picksTabWeek
    case "gems": Copy.Home.picksTabGems
    default: title
    }
}

func pickListHint(_ id: String) -> String? {
    switch id {
    case "new": Copy.Home.picksHintNew
    case "now": Copy.Home.picksHintNow
    case "week": Copy.Home.picksHintWeek
    case "gems": Copy.Home.picksHintGems
    default: nil
    }
}

func pickKindName(_ kind: String) -> String {
    switch kind {
    case "manhwa": Copy.Home.picksManhwa
    case "manhua": Copy.Home.picksManhua
    case "manga": Copy.Home.picksManga
    default: kind.capitalized
    }
}

func pickStatusName(_ status: String?) -> String? {
    switch status {
    case "RELEASING": Copy.Home.picksOngoing
    case "FINISHED": Copy.Home.picksFinished
    case "HIATUS": Copy.Home.picksOnHiatus
    case "CANCELLED": Copy.Home.picksCancelled
    case "NOT_YET_RELEASED": Copy.Home.picksSoon
    default: nil
    }
}

extension PickView {
    /// `Manhwa · 2025`
    var meta: String { [pickKindName(kind), year.map { String($0) }].compactMap { $0 }.joined(separator: " · ") }

    /// `Manhwa · 78 / 100`
    var kindAndRating: String { [pickKindName(kind), rating.map { Copy.Home.picksRating(Int($0)) }].compactMap { $0 }.joined(separator: " · ") }

    /// What VoiceOver says about a card: one line, in the order the eye reads it.
    var spoken: String {
        [title, pickKindName(kind), rating.map { Copy.Home.picksRating(Int($0)) }, Copy.Home.picksThreads(Int(mentions)), from.isEmpty ? nil : from]
            .compactMap { $0 }.joined(separator: ", ")
    }
}
