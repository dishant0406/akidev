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
@MainActor @Observable
final class PicksModel {
    private(set) var view: PicksView?
    private(set) var failed = false
    /// `all`, or one of `manhwa`, `manga`, `manhua`.
    var kind = "all" { didSet { if kind != oldValue { if let kind = AnalyticsPickKindFilter(rawValue: kind) { Events.picksKindFiltered(kind: kind) } } } }
    private static let threeDays: Int64 = 3 * 24 * 3_600_000

    /// `force`: a pull to refresh, which asks the network even when a recent copy is kept.
    func load(_ engine: Engine, force: Bool = false) async {
        do {
            view = try await engine.picks(force: force)
            failed = view == nil
        } catch {
            failed = true
        }
        if force { Events.picksRefreshed(ok: !failed, cached: view?.offline ?? false) }
    }

    /// Older than three days means the daily job stopped: "being read right now" is no longer true, so it is left out.
    private var stale: Bool {
        guard let view, view.generatedMs > 0 else { return false }
        return Int64(Date().timeIntervalSince1970 * 1000) - view.generatedMs > Self.threeDays
    }

    private var lists: [PickListView] {
        (view?.lists ?? []).filter { !($0.id == "now" && stale) }
    }

    /// The pills: All, then each kind that has a pick.
    var kinds: [(id: String, title: String)] {
        let present = Set(lists.flatMap { $0.picks.map(\.kind) })
        let all: [(id: String, title: String)] = [("manhwa", Copy.Home.picksManhwa), ("manga", Copy.Home.picksManga), ("manhua", Copy.Home.picksManhua)]
        return [("all", Copy.Home.picksAll)] + all.filter { present.contains($0.id) }
    }

    /// The lists for the chosen pill, without the empty ones.
    var shown: [PickListView] {
        lists.compactMap { list in
            let picks = kind == "all" ? list.picks : list.picks.filter { $0.kind == kind }
            return picks.isEmpty ? nil : PickListView(id: list.id, title: list.title, picks: picks)
        }
    }

    var updated: String? {
        guard let view, view.generatedMs > 0 else { return nil }
        let ago = RelativeDateTimeFormatter().localizedString(for: Date(timeIntervalSince1970: Double(view.generatedMs) / 1000), relativeTo: .now)
        return Copy.Home.picksUpdated(ago)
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
