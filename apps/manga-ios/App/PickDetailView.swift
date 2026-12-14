import AkiAnalytics
import AkiManga
import SwiftUI

/// One source that has the title: the best match first, then the others it found.
struct PickFound: Identifiable {
    let source: SourceInfo
    let matches: [PickMatch]
    var id: String { source.id }
    var best: PickMatch { matches[0] }
}

/// A search result the core accepted, with what it said about it.
struct PickMatch: Identifiable {
    let card: Card
    let match: PickMatchView
    var id: String { card.id }
}

/// Asks every installed source that can search whether it has a title, all at once. A slow or broken source shows its own state
/// and does not hold the others back. The rows a person sees come from `found`, which only ever grows at the bottom.
@MainActor @Observable
final class PickSearch {
    enum Outcome { case found([PickMatch]), none, failed(String) }

    private(set) var sources: [SourceInfo] = []
    /// Sources that answered, in the order they answered (shown rows never move, new ones are added below).
    private(set) var found: [PickFound] = []
    private(set) var failed: [(source: SourceInfo, message: String)] = []
    private(set) var empty: [SourceInfo] = []
    private(set) var running = false
    private(set) var ran = false
    /// The source the main button reads on. It is chosen once and never changes.
    private(set) var chosen: PickFound?
    private var task: Task<Void, Never>?
    /// The sources that have not answered yet.
    private var pending: Set<String> = []

    var total: Int { sources.count }
    var finished: Bool { ran && !running }

    func start(_ engine: Engine, sources all: [SourceInfo], order: [SourceInfo], pick: PickView) {
        task?.cancel()
        sources = all.filter(\.canSearch)
        found = []
        failed = []
        empty = []
        chosen = nil
        pending = Set(sources.map(\.id))
        ran = true
        running = !sources.isEmpty
        task = Task { await run(engine, sources: sources, order: order, pick: pick) }
    }

    /// Asks again only the sources that failed.
    func retry(_ engine: Engine, order: [SourceInfo], pick: PickView) {
        let again = failed.map(\.source)
        guard !again.isEmpty else { return }
        failed = []
        pending.formUnion(again.map(\.id))
        running = true
        task = Task { await run(engine, sources: again, order: order, pick: pick) }
    }

    private func run(_ engine: Engine, sources asked: [SourceInfo], order: [SourceInfo], pick: PickView) async {
        let wanted = [pick.title] + pick.names
        let extra = Array(pick.names.prefix(2))
        await withTaskGroup(of: (SourceInfo, Outcome).self) { group in
            for source in asked {
                group.addTask {
                    // The result is kept in a variable first, as in GlobalSearchModel: see the note there.
                    let outcome = await Self.look(engine, source: source, title: pick.title, extra: extra, wanted: wanted)
                    return (source, outcome)
                }
            }
            for await (source, outcome) in group {
                if Task.isCancelled { return }
                pending.remove(source.id)
                switch outcome {
                case .found(let matches): found.append(PickFound(source: source, matches: matches))
                case .none: empty.append(source)
                case .failed(let message): failed.append((source, message))
                }
                lock(order: order)
            }
        }
        if Task.isCancelled { return }
        running = false
        lock(order: order, force: true)
        Events.pickSourceSearched(matches: found.count)
    }

    /// One source: the main title, then the first two other names when it found nothing. Ten seconds each.
    private nonisolated static func look(_ engine: Engine, source: SourceInfo, title: String, extra: [String], wanted: [String]) async -> Outcome {
        var lastError: String?
        for term in [title] + extra {
            do {
                let results = try await withTimeout(seconds: 10) { try await engine.search(source: source.id, term: term, page: 1, choices: []).items }
                let matches = results.compactMap { card -> PickMatch? in
                    engine.pickMatch(wanted: wanted, found: card.title).map { PickMatch(card: card, match: $0) }
                }
                if !matches.isEmpty {
                    let ordered = matches.filter { $0.match.exact } + matches.filter { !$0.match.exact }
                    return .found(Array(ordered.prefix(3)))
                }
                lastError = nil
            } catch is PickTimeout {
                lastError = Copy.Home.picksNoAnswer
                break
            } catch {
                lastError = describe(error, report: false).message
                break
            }
        }
        return lastError.map { .failed($0) } ?? .none
    }

    /// The main button locks once. It locks as soon as the best exact match so far comes from a source with no higher-ranked source
    /// (earlier in your source order) still searching. A higher-ranked source that finished with nothing does not hold it. It also
    /// locks when every source has answered, or after six seconds. A close match counts only when there is no exact one at the end.
    private func lock(order: [SourceInfo], force: Bool = false) {
        guard chosen == nil else { return }
        if force || pending.isEmpty { return choose(order: order) }
        let best = found.filter { $0.best.match.exact }.min { rank($0.source.id, order) < rank($1.source.id, order) }
        guard let best, !pending.contains(where: { rank($0, order) < rank(best.source.id, order) }) else { return }
        chosen = best
    }

    private func choose(order: [SourceInfo]) {
        guard chosen == nil else { return }
        chosen = found.sorted { a, b in
            if a.best.match.exact != b.best.match.exact { return a.best.match.exact }
            return rank(a.source.id, order) < rank(b.source.id, order)
        }.first
    }

    private func rank(_ id: String, _ order: [SourceInfo]) -> Int { order.firstIndex { $0.id == id } ?? Int.max }

    /// After six seconds the button settles with what is known, even if slow sources are still looking.
    func settle(order: [SourceInfo]) { lock(order: order, force: true) }
}

/// Throws when `body` takes longer than `seconds`.
private func withTimeout<T: Sendable>(seconds: Double, _ body: @escaping @Sendable () async throws -> T) async throws -> T {
    try await withThrowingTaskGroup(of: T.self) { group in
        group.addTask { try await body() }
        group.addTask {
            try await Task.sleep(for: .seconds(seconds))
            throw PickTimeout()
        }
        let first = try await group.next()!
        group.cancelAll()
        return first
    }
}

struct PickTimeout: Error {}

/// One title people talk about: what it is, why people talk about it, and where in your sources you can read it.
struct PickDetailView: View {
    let pick: PickView
    /// Which list it was opened from and its place there, for the reports.
    var list = ""
    var rank = 1
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var search = PickSearch()
    @State private var expanded = false
    @State private var shownHeight: CGFloat = 0
    @State private var fullHeight: CGFloat = 0
    @State private var showsMissing = false
    @State private var versions: PickFound?
    /// Reported once: coming back from a series runs the task again, which is not opening the title.
    @State private var reported = false
    /// A version chosen in the sheet: the sheet cannot push onto this screen's stack, so the choice is passed back here.
    @State private var opened: SeriesRef?
    @Namespace private var zoom
    private let heroHeight: CGFloat = 420

    var body: some View {
        ZStack(alignment: .top) {
            ScrollView {
                VStack(spacing: 0) {
                    hero
                    sheet
                }
            }
            .ignoresSafeArea(edges: .top)
            .scrollIndicators(.hidden)
            .background(Aki.background)

            // Pinned over the scrolling page, so back is always there and always takes the tap.
            VStack {
                AkiGlassGroup(spacing: 12) {
                    HStack { AkiIconButton(symbol: "back", label: Copy.Series.back, onMedia: true) { dismiss() }; Spacer() }
                }
                .padding(.horizontal, 16).padding(.top, 4)
                Spacer()
            }
        }
        .akiNoNavigationBar()
        .hidesTabBar()
        .akiSheet(item: $versions) { found in
            VersionsSheet(found: found) { card in
                versions = nil
                opened = SeriesRef(source: found.source.id, id: card.id, title: card.title, cover: card.cover)
            }
        }
        .navigationDestination(item: $opened) { SeriesView(ref: $0) }
        .analyticsScreen(.pickDetail)
        .task {
            if !reported {
                reported = true
                // The list and kind come from the server: only the known ones are sent.
                if let list = AnalyticsPickList(rawValue: list), let kind = AnalyticsPickKind(rawValue: pick.kind) { Events.pickOpened(list: list, rank: rank, kind: kind) }
            }
            search.start(model.engine, sources: model.visibleSources, order: model.visibleSources, pick: pick)
            try? await Task.sleep(for: .seconds(6))
            search.settle(order: model.visibleSources)
        }
    }

    // MARK: hero

    private var hero: some View {
        GeometryReader { geo in
            let stretch = max(geo.frame(in: .global).minY, 0)
            ZStack(alignment: .bottomLeading) {
                AkiImage(url: pick.cover, placeholder: 1.4, fill: true, free: true)
                    .frame(width: geo.size.width, height: heroHeight + stretch)
                LinearGradient(colors: [Aki.scrimTop, .clear, Aki.scrimBottom], startPoint: .top, endPoint: .bottom)
                VStack(alignment: .leading, spacing: 8) {
                    AkiText(pick.title, .display, tone: .onMedia, lines: 3).accessibilityAddTraits(.isHeader)
                    if !pick.tags.isEmpty {
                        AkiText(pick.tags.prefix(4).joined(separator: " · "), .caption, tone: .onMedia, lines: 1)
                    }
                }
                .padding(.horizontal, 20).padding(.bottom, 46)
                .frame(maxWidth: 720, alignment: .leading)
                .frame(maxWidth: .infinity)
            }
            .frame(width: geo.size.width, height: heroHeight + stretch, alignment: .bottom)
            .clipped()
            .offset(y: -stretch)
        }
        .frame(height: heroHeight)
    }

    // MARK: sheet

    private var sheet: some View {
        VStack(alignment: .leading, spacing: 22) {
            action
            facts
            synopsis
            why
            whereToRead
        }
        .padding(.horizontal, 20).padding(.top, 22).padding(.bottom, 60)
        .frame(maxWidth: 720)
        .frame(maxWidth: .infinity)
        .background(Aki.background, in: UnevenRoundedRectangle(topLeadingRadius: Aki.sheetRadius, topTrailingRadius: Aki.sheetRadius, style: .continuous))
        .offset(y: -30)
    }

    // MARK: the one main action

    @ViewBuilder private var action: some View {
        if let chosen = search.chosen {
            AkiSeriesLink(source: chosen.source.id, id: chosen.best.card.id, title: chosen.best.card.title, cover: chosen.best.card.cover, place: "pick-action", in: zoom) {
                actionFace(Copy.Home.picksReadOn(chosen.source.name), icon: "play-solid", filled: true)
            }
        } else if search.total == 0 || search.finished {
            AkiButton(Copy.Home.picksAddSource, icon: "sources", variant: .primary, size: .large, fullWidth: true) { model.tab = .sources }
        } else {
            actionFace(Copy.Home.picksLooking(search.total), spinner: true, filled: false)
        }
    }

    private func actionFace(_ title: String, icon: String? = nil, spinner: Bool = false, filled: Bool) -> some View {
        HStack(spacing: 10) {
            if spinner { AkiSpinner() }
            if let icon { AkiIcon(icon, size: 15, tone: .onPrimary) }
            AkiText(title, .bodyStrong, tone: filled ? .onPrimary : .muted, lines: 1, align: .center)
        }
        .frame(maxWidth: .infinity, minHeight: 52)
        .background(filled ? Aki.primary : Aki.secondary, in: Capsule())
        .contentShape(Capsule())
    }

    // MARK: facts

    private var factItems: [(label: String, value: String)] {
        [(Copy.Home.picksFactKind, pickKindName(pick.kind)),
         (Copy.Home.picksFactStatus, pickStatusName(pick.status)),
         (Copy.Home.picksFactYear, pick.year.map { String($0) }),
         (Copy.Home.picksFactRating, pick.rating.map { Copy.Home.picksRating(Int($0)) })]
            .compactMap { item in item.1.map { (item.0, $0) } }
    }

    @ViewBuilder private var facts: some View {
        if !factItems.isEmpty { factsCard }
    }

    private var factsCard: some View {
        AkiCard(padding: 16) {
            VStack(spacing: 14) {
                HStack(alignment: .top, spacing: 8) {
                    ForEach(factItems, id: \.label) { fact in
                        VStack(spacing: 4) {
                            AkiText(fact.label, .caption, tone: .muted, lines: 1, align: .center)
                            AkiText(fact.value, .bodyStrong, lines: 2, align: .center)
                        }
                        .frame(maxWidth: .infinity)
                        .accessibilityElement(children: .combine)
                    }
                }
                AkiText(Copy.Home.picksThreads(Int(pick.mentions)), .caption, tone: .muted, align: .center)
            }
        }
    }

    // MARK: synopsis

    @ViewBuilder private var synopsis: some View {
        if let text = pick.summary, !text.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
                AkiText(text, .body, lines: expanded ? nil : 3)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { shownHeight = $0 }
                    // The same text at full height, unseen: when it is taller than what shows, "More" has something to reveal.
                    .background(alignment: .top) {
                        AkiText(text, .body).fixedSize(horizontal: false, vertical: true).hidden().accessibilityHidden(true)
                            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { fullHeight = $0 }
                    }
                if !expanded && fullHeight > shownHeight + 1 {
                    AkiTap { withAnimation(AkiMotion.settle(reduceMotion)) { expanded = true } } label: {
                        AkiText(Copy.Home.picksMore, .bodyStrong, tone: .text).frame(minHeight: 44, alignment: .leading)
                    }
                }
            }
        }
    }

    // MARK: why people talk about it

    @ViewBuilder private var why: some View {
        if !pick.sources.isEmpty {
            VStack(alignment: .leading, spacing: 10) {
                AkiText(Copy.Home.picksWhy, .heading).accessibilityAddTraits(.isHeader)
                ForEach(pick.sources, id: \.url) { source in
                    if let url = URL(string: source.url) {
                        AkiTap {
                            Events.pickLinkOpened(kind: AnalyticsPickLink(rawValue: source.kind) ?? .reddit)
                            openURL(url)
                        } label: {
                            AkiCard(padding: 12) {
                                HStack(spacing: 12) {
                                    AkiIcon(source.kind == "instagram" ? "play" : "chats", size: 18, tone: .text)
                                        .frame(width: 40, height: 40)
                                        .background(Aki.secondary, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                                    VStack(alignment: .leading, spacing: 2) {
                                        AkiText(source.label, .bodyStrong, lines: 1)
                                        // A reel has no better name than its kind, so the kind is not said twice.
                                        let kind = source.kind == "instagram" ? Copy.Home.picksInstagram : Copy.Home.picksReddit
                                        if kind != source.label { AkiText(kind, .caption, tone: .muted, lines: 1) }
                                    }
                                    Spacer(minLength: 0)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // MARK: where you can read it

    private var whereToRead: some View {
        VStack(alignment: .leading, spacing: 12) {
            AkiText(Copy.Home.picksWhere, .heading).accessibilityAddTraits(.isHeader)
            if search.total == 0 {
                noSources
            } else {
                AkiText(statusLine, .caption, tone: .muted)
                ForEach(search.found) { item in row(item) }
                if search.running { placeholderRow }
                if search.finished { ended }
            }
        }
        .akiAnimation(value: search.found.count)
    }

    private var statusLine: String {
        search.finished ? Copy.Home.picksFoundIn(search.found.count, search.total) : Copy.Home.picksSearched(search.found.count + search.empty.count + search.failed.count, search.total)
    }

    private func row(_ item: PickFound) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            card(item)
            if item.matches.count > 1 {
                AkiTap { versions = item } label: {
                    AkiText(Copy.Home.picksMoreVersions(item.matches.count - 1), .captionStrong, tone: .muted).frame(minHeight: 44, alignment: .leading).padding(.horizontal, 14)
                }
            }
        }
    }

    private func card(_ item: PickFound) -> some View {
        let best = item.best
        return AkiSeriesLink(source: item.source.id, id: best.card.id, title: best.card.title, cover: best.card.cover, place: "pick-row", in: zoom) {
            AkiCard(padding: 10) {
                HStack(spacing: 12) {
                    AkiImage(url: best.card.cover, placeholder: 1.5, fill: true)
                        .frame(width: 48, height: 72)
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    VStack(alignment: .leading, spacing: 6) {
                        AkiText(best.match.title, .bodyStrong, lines: 2)
                        AkiText(secondLine(item), .caption, tone: .muted, lines: 1)
                        let chips = chips(item)
                        if !chips.isEmpty { AkiFlow(spacing: 6) { ForEach(chips, id: \.self) { AkiBadge($0) } } }
                    }
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 72)
            }
        }
        .accessibilityElement(children: .combine)
    }

    private func secondLine(_ item: PickFound) -> String {
        [item.source.name, item.best.card.chapters.map { Copy.Home.picksChapters(Int($0)) }].compactMap { $0 }.joined(separator: " · ")
    }

    private func chips(_ item: PickFound) -> [String] {
        var out: [String] = []
        if !item.best.match.exact { out.append(Copy.Home.picksSimilar) }
        out += item.best.match.labels
        return out
    }

    private var placeholderRow: some View {
        AkiCard(padding: 10) { AkiSpinner().frame(maxWidth: .infinity, minHeight: 72) }
            .opacity(0.6)
            .accessibilityHidden(true)
    }

    private var noSources: some View {
        AkiCard(padding: 18) {
            VStack(alignment: .leading, spacing: 8) {
                AkiText(Copy.Home.picksNoSources, .bodyStrong)
                AkiText(Copy.Home.picksNoSourcesBody, .caption, tone: .muted)
            }
        }
    }

    @ViewBuilder private var ended: some View {
        if search.found.isEmpty {
            AkiCard(padding: 18) {
                VStack(alignment: .leading, spacing: 10) {
                    AkiText(Copy.Home.picksNotInYours, .bodyStrong)
                    AkiText(Copy.Home.picksSearchedFor(search.total, pick.title), .caption, tone: .muted)
                    AkiButton(Copy.Home.picksSearchAgain, variant: .glass, size: .small) {
                        search.start(model.engine, sources: model.visibleSources, order: model.visibleSources, pick: pick)
                    }
                }
            }
        }
        if !search.empty.isEmpty && !search.found.isEmpty {
            AkiTap { withAnimation(AkiMotion.settle(reduceMotion)) { showsMissing.toggle() } } label: {
                AkiText(Copy.Home.picksNotInSources(search.empty.count), .caption, tone: .muted).frame(minHeight: 44, alignment: .leading)
            }
            if showsMissing { AkiText(search.empty.map(\.name).joined(separator: ", "), .caption, tone: .muted) }
        }
        if !search.failed.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                AkiText(Copy.Home.picksCouldNotSearch(search.failed.count), .caption, tone: .muted)
                ForEach(search.failed, id: \.source.id) { item in
                    AkiText("\(item.source.name): \(item.message)", .caption, tone: .muted, lines: 2)
                }
                AkiButton(Copy.Home.picksTryAgain, variant: .ghost, size: .small) {
                    search.retry(model.engine, order: model.visibleSources, pick: pick)
                }
            }
        }
    }
}

/// Every match one source found, when it found more than one.
private struct VersionsSheet: View {
    let found: PickFound
    let open: (Card) -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                AkiText(found.source.name, .title)
                ForEach(found.matches) { item in
                    AkiTap { open(item.card) } label: {
                        AkiListCard(thumbnail: item.card.cover, label: found.source.name, title: item.match.title, badges: item.match.labels)
                    }
                }
            }
            .padding(20)
        }
    }
}
