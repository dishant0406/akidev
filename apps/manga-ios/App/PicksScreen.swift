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

/// What people talk about: one row of pills (the four lists, then the genres) and under it one list, in one shape.
/// Every title opens its own page.
struct PicksScreen: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var picks = PicksModel()
    @State private var loaded = false
    /// Reported once: coming back from a title shows this screen again, which is not opening it.
    @State private var opened = false
    @Namespace private var zoom

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                header
                content
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .akiPage()
        }
        .akiRefreshable { await load(force: true) }
        .overlay { if loading { AkiOpeningLoader(accessibility: Copy.Ui.loading) } }
        .underTabBar()
        .background(AkiBackdrop())
        .akiNoNavigationBar()
        .hidesTabBar()
        .akiDestination(for: PickRoute.self) { PickDetailView(pick: $0.pick, list: $0.list, rank: $0.rank).akiZoom(from: $0.origin, in: zoom) }
        .analyticsScreen(.picks)
        .onAppear { if !opened { opened = true; Events.picksOpened(from: .searchBar) } }
        .task { await load() }
        .onChange(of: picks.place) { Task { await picks.loadGenre(model.engine) } }
        .akiAnimation(value: picks.view?.generatedMs)
        .akiAnimation(value: picks.place)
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

    /// Nothing to show yet and an answer on its way: the app's own ring stands in, in the middle of the screen. Nothing grey is drawn.
    private var loading: Bool {
        if picks.view == nil { return !loaded }
        return picks.current == nil && picks.isGenre && !picks.genreFailed
    }

    @ViewBuilder private var content: some View {
        if picks.view == nil && !loaded {
            EmptyView()
        } else if picks.view == nil {
            empty
        } else {
            AkiChips(items: picks.places, selection: Binding(get: { picks.place }, set: { picks.choose($0) }))
            if let hint = picks.hint { AkiText(hint, .caption, tone: .muted) }
            list
        }
    }

    /// The chosen list. While a genre that was never kept is on its way, the ring in the middle of the screen stands in.
    @ViewBuilder private var list: some View {
        if let list = picks.current {
            LazyVStack(spacing: 0) {
                ForEach(Array(list.picks.enumerated()), id: \.element.anilist) { index, pick in
                    link(pick, in: list) {
                        AkiPickRow(rank: index + 1, title: pick.title, cover: pick.cover, kind: pickKindName(pick.kind),
                                   threads: Copy.Home.picksThreads(Int(pick.mentions)), divider: index > 0)
                    }
                    .accessibilityLabel("\(Copy.Ui.numberRank(index + 1)), \(pick.spoken)")
                }
            }
        } else if picks.isGenre && !picks.genreFailed {
            EmptyView()
        } else {
            empty
        }
    }

    private var empty: some View {
        AkiEmptyState(title: picks.isGenre ? Copy.Home.picksGenreNothing(picks.genreTitle) : Copy.Home.picksEmptyTitle,
                      message: Copy.Home.picksUnavailable,
                      action: (Copy.Home.picksTryAgain, { Task { await retry() } }))
            .frame(minHeight: 320)
    }

    private func retry() async {
        if picks.isGenre {
            await picks.loadGenre(model.engine, force: true)
        } else {
            loaded = false
            await load(force: true)
        }
    }

    /// One title opens its page, zooming out of the row it was tapped on.
    private func link<Label: View>(_ pick: PickView, in list: PickListView, @ViewBuilder _ label: @escaping () -> Label) -> some View {
        let tag = "\(list.id)-\(pick.anilist)"
        let rank = (list.picks.firstIndex { $0.anilist == pick.anilist } ?? 0) + 1
        return AkiLink(value: PickRoute(pick: pick, origin: tag, list: picks.isGenre ? "genre" : list.id, rank: rank), label: label)
            .matchedTransitionSource(id: tag, in: zoom)
            .accessibilityElement(children: .combine)
            .accessibilityLabel(pick.spoken)
    }
}
