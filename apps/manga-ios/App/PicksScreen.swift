import AkiAnalytics
import AkiManga
import SwiftUI

/// The round button in the Home search row that opens the picks. The screen zooms out of it.
struct PicksButton: View {
    let space: Namespace.ID

    var body: some View {
        AkiLink(value: PicksRoute()) {
            AkiIconButton(symbol: "chats", label: Copy.Home.picksButton) {}.face.akiGlass(.circle)
        }
        .matchedTransitionSource(id: "picks", in: space)
        .accessibilityLabel(Copy.Home.picksButton)
        .frame(minWidth: 44, minHeight: 44)
    }
}

/// What people talk about: four lists, each in its own shape. A new title leads, in a card of its own; the rest are a row of wide cards,
/// a ranked list and a row of tall covers. Every title opens its own page.
struct PicksScreen: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var picks = PicksModel()
    @State private var loaded = false
    /// The ranked list shows five places; this opens the rest.
    @State private var showAll = false
    /// Reported once: coming back from a title shows this screen again, which is not opening it.
    @State private var opened = false
    @Namespace private var zoom
    private let places = 5

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                header
                content
            }
            .akiPage()
        }
        .akiRefreshable { await load(force: true) }
        .underTabBar()
        .background(AkiBackdrop())
        .akiNoNavigationBar()
        .hidesTabBar()
        .akiDestination(for: PickRoute.self) { PickDetailView(pick: $0.pick, list: $0.list, rank: $0.rank).akiZoom(from: $0.origin, in: zoom) }
        .analyticsScreen(.picks)
        .onAppear { if !opened { opened = true; Events.picksOpened(from: .searchBar) } }
        .task { await load() }
        .onChange(of: picks.genre) {
            showAll = false
            Task { await picks.loadGenre(model.engine) }
        }
        .akiAnimation(value: picks.view?.generatedMs)
        .akiAnimation(value: picks.genre)
    }

    private func load(force: Bool = false) async {
        await picks.load(model.engine, force: force)
        loaded = true
    }

    private var header: some View {
        HStack(alignment: .top, spacing: 12) {
            AkiIconButton(symbol: "back", label: Copy.Series.back) { dismiss() }
            VStack(alignment: .leading, spacing: 2) {
                AkiText(Copy.Home.picksTitle, .title, lines: 1)
                if let updated = picks.updated { AkiText(updated, .caption, tone: .muted, lines: 1) }
            }
        }
    }

    @ViewBuilder private var content: some View {
        if picks.view == nil && !loaded {
            AkiPicksSkeleton()
        } else if picks.view == nil {
            AkiEmptyState(title: Copy.Home.picksEmptyTitle, message: Copy.Home.picksUnavailable, action: (Copy.Home.picksTryAgain, { Task { await load() } })).frame(minHeight: 320)
        } else {
            if !picks.places.isEmpty { AkiChips(items: picks.places, selection: $picks.genre) }
            if picks.genre == PicksModel.top { topPicks } else { genrePicks }
        }
    }

    /// The four lists.
    @ViewBuilder private var topPicks: some View {
        if picks.shown.isEmpty {
            AkiEmptyState(title: Copy.Home.picksEmptyTitle, message: Copy.Home.picksUnavailable, action: (Copy.Home.picksTryAgain, { Task { await load(force: true) } })).frame(minHeight: 320)
        }
        ForEach(picks.shown, id: \.id) { list in
            switch list.id {
            case "new": newest(list)
            case "now": reading(list)
            case "week": ranked(list, title: list.title, hint: Copy.Home.picksHintWeek, places: places)
            default: gems(list)
            }
        }
    }

    /// One genre: its list, ranked. The kept copy shows at once; while there is none, a skeleton stands in.
    @ViewBuilder private var genrePicks: some View {
        if let list = picks.genreList {
            ranked(list, title: nil, hint: nil, places: 10)
        } else if picks.genreFailed {
            AkiEmptyState(title: Copy.Home.picksGenreNothing(picks.genreTitle), message: Copy.Home.picksUnavailable, action: (Copy.Home.picksTryAgain, { Task { await picks.loadGenre(model.engine, force: true) } })).frame(minHeight: 320)
        } else {
            AkiPicksSkeleton()
        }
    }

    /// One title opens its page, zooming out of the card it was tapped on.
    private func link<Label: View>(_ pick: PickView, in list: PickListView, @ViewBuilder _ label: @escaping () -> Label) -> some View {
        let tag = "\(list.id)-\(pick.anilist)"
        let rank = (list.picks.firstIndex { $0.anilist == pick.anilist } ?? 0) + 1
        return AkiLink(value: PickRoute(pick: pick, origin: tag, list: picks.genre == PicksModel.top ? list.id : "genre", rank: rank), label: label)
            .matchedTransitionSource(id: tag, in: zoom)
            .accessibilityElement(children: .combine)
            .accessibilityLabel(pick.spoken)
    }

    private func newest(_ list: PickListView) -> some View {
        AkiShelf(title: list.title, subtitle: Copy.Home.picksHintNew) {
            ForEach(Array(list.picks.enumerated()), id: \.element.anilist) { index, pick in
                link(pick, in: list) {
                    AkiPickHero(title: pick.title, cover: pick.cover, tag: Copy.Home.picksBadgeNew, meta: pick.kindAndRating, from: pick.from, summary: pick.summary ?? pick.tags.joined(separator: " · "),
                                counter: list.picks.count > 1 ? Copy.Home.picksCounter(index + 1, list.picks.count) : nil, single: list.picks.count == 1)
                }
            }
        }
    }

    private func reading(_ list: PickListView) -> some View {
        AkiShelf(title: list.title, subtitle: Copy.Home.picksHintNow) {
            ForEach(list.picks, id: \.anilist) { pick in
                link(pick, in: list) {
                    AkiPickWide(title: pick.title, cover: pick.cover, meta: pick.meta, from: pick.from, threads: Copy.Home.picksThreads(Int(pick.mentions)))
                }
            }
        }
    }

    private func ranked(_ list: PickListView, title: String?, hint: String?, places: Int) -> some View {
        let rows = showAll ? list.picks : Array(list.picks.prefix(places))
        return VStack(alignment: .leading, spacing: 12) {
            if let title { AkiSectionHeader(title: title, hint: hint) }
            AkiPickRanking {
                ForEach(Array(rows.enumerated()), id: \.element.anilist) { index, pick in
                    link(pick, in: list) {
                        AkiPickRankRow(rank: index + 1, title: pick.title, cover: pick.cover, hook: pick.summary,
                                       detail: [Copy.Home.picksThreads(Int(pick.mentions)), pick.from].filter { !$0.isEmpty }.joined(separator: " · "),
                                       rating: pick.rating.map { String($0) }, divider: index > 0)
                    }
                    .accessibilityLabel("\(Copy.Ui.numberRank(index + 1)), \(pick.spoken)")
                }
            }
            if list.picks.count > places {
                AkiButton(showAll ? Copy.Home.picksShowLess : Copy.Home.picksShowAll(list.picks.count), icon: showAll ? nil : "down", variant: .ghost, size: .small) { showAll.toggle() }
                    .frame(maxWidth: .infinity)
            }
        }
        .akiAnimation(value: showAll)
    }

    private func gems(_ list: PickListView) -> some View {
        AkiShelf(title: list.title, subtitle: list.id == "gems" ? Copy.Home.picksHintGems : nil) {
            ForEach(list.picks, id: \.anilist) { pick in
                link(pick, in: list) {
                    AkiPickPoster(title: pick.title, cover: pick.cover, rating: pick.rating.map { String($0) }, caption: [pickKindName(pick.kind), Copy.Home.picksThreads(Int(pick.mentions))].joined(separator: " · "))
                }
            }
        }
    }
}
