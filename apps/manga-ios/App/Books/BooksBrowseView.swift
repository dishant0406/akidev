import AkiAnalytics
import AkiManga
import SwiftUI

/// Where books are found: one search across every catalogue the person added, and the catalogues themselves to open.
struct BooksBrowseView: View {
    @Environment(AppModel.self) private var model
    @State private var catalogues: [CatalogueInfo] = []
    @State private var term = ""
    @State private var search = BookSearchAcross()
    @State private var adding = false
    @State private var address = ""
    @State private var problem: (title: String, message: String)?

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    AkiHeader(title: Copy.Home.browse, subtitle: catalogues.isEmpty ? Copy.Books.findBooksToRead : Copy.Books.catalogueCount(catalogues.count)) {
                        AkiIconButton(symbol: "add", label: Copy.Books.addCatalogue, tint: Aki.primary) { adding = true }
                    }
                    if catalogues.isEmpty {
                        AkiEmptyState(title: Copy.Books.noCatalogueTitle, message: Copy.Books.noCatalogueMessage, action: (Copy.Books.addCatalogue, { adding = true })).frame(minHeight: 340)
                    } else {
                        AkiInput(placeholder: Copy.Books.searchEveryCatalogue, text: $term, icon: "search", onSubmit: { Task { await search.run(model.engine, catalogues: catalogues, term: term) } }, onClear: { search.clear() })
                        if search.groups.isEmpty {
                            AkiSection(title: Copy.Books.catalogues) {
                                ForEach(catalogues, id: \.url) { catalogue in
                                    AkiLink(value: CatalogueRef(url: catalogue.url, name: catalogue.name, search: nil)) {
                                        AkiRow(title: catalogue.name, subtitle: catalogue.url, icon: "book-solid", showsChevron: true)
                                    }
                                    .akiContextMenu([AkiMenuItem(title: Copy.Books.removeCatalogue, icon: "trash", destructive: true) { try? model.engine.removeCatalogue(url: catalogue.url); load() }])
                                }
                            }
                        } else {
                            results
                        }
                    }
                }
                .akiPage(narrow: true)
            }
            .underTabBar()
            .background(AkiBackdrop())
            .akiNoNavigationBar()
            .akiDestination(for: CatalogueRef.self) { CatalogueView(ref: $0) }
        }
        .analyticsScreen(.booksBrowse)
        .onAppear(perform: load)
        .akiPrompt(Copy.Books.addBookCatalogue, message: Copy.Books.addCatalogueMessage, placeholder: Copy.Books.catalogueAddressPlaceholder, confirm: Copy.Books.addCatalogueConfirm, text: $address, isPresented: $adding) {
            let link = address
            address = ""
            Task {
                do {
                    _ = try await model.engine.addCatalogue(url: link)
                    Events.catalogueAdded(ok: true)
                    load()
                } catch {
                    Events.catalogueAdded(ok: false)
                    problem = describe(error, Copy.Books.couldNotAddCatalogue)
                }
            }
        }
        .akiAlert(problem?.title ?? "", message: problem?.message, isPresented: Binding(get: { problem != nil }, set: { if !$0 { problem = nil } }))
    }

    /// What each catalogue found, as its answer arrives.
    private var results: some View {
        VStack(alignment: .leading, spacing: 22) {
            ForEach(search.groups) { group in
                VStack(alignment: .leading, spacing: 10) {
                    AkiText(group.name, .heading).accessibilityAddTraits(.isHeader)
                    switch group.state {
                    case .loading: AkiListSkeleton(rows: 2)
                    case .failed(let message): AkiText(message, .caption, tone: .muted)
                    case .done(let items):
                        if items.isEmpty { AkiText(Copy.Books.noBooksFound, .caption, tone: .muted) }
                        LazyVStack(spacing: 12) { ForEach(Array(items.prefix(8).enumerated()), id: \.offset) { _, item in CatalogueItemRow(item: item, search: group.search) } }
                    }
                }
            }
        }
    }

    private func load() { catalogues = (try? model.engine.catalogues()) ?? [] }
}

/// One search sent to every catalogue that can be searched; each answers on its own and a slow one does not hold the others.
@MainActor @Observable
final class BookSearchAcross {
    enum State { case loading, done([CatalogueItem]), failed(String) }
    struct Group: Identifiable {
        let id: String
        let name: String
        var search: String?
        var state: State
    }

    private(set) var groups: [Group] = []
    private var term = ""

    func clear() {
        term = ""
        groups = []
    }

    func run(_ engine: Engine, catalogues: [CatalogueInfo], term words: String) async {
        let words = words.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return clear() }
        term = words
        groups = catalogues.map { Group(id: $0.url, name: $0.name, search: nil, state: .loading) }
        await withTaskGroup(of: (String, String?, State).self) { group in
            for catalogue in catalogues {
                group.addTask {
                    do {
                        // A catalogue says where it is searched on its first page.
                        guard let address = try await engine.catalogueFeed(url: catalogue.url).search else { return (catalogue.url, nil, .failed(Copy.Books.catalogueNoSearch)) }
                        // Kept in a variable first: `try await` inside a returned value broke Release builds on a phone (see GlobalSearchView).
                        let found = try await engine.catalogueSearch(search: address, term: words).items
                        return (catalogue.url, address, .done(found))
                    } catch { return (catalogue.url, nil, .failed(describe(error).message)) }
                }
            }
            for await (url, address, state) in group where term == words {
                if let at = groups.firstIndex(where: { $0.id == url }) {
                    groups[at].search = address
                    groups[at].state = state
                }
            }
        }
        guard term == words else { return }
        let found = groups.reduce(0) { total, group in if case .done(let items) = group.state { total + items.count } else { total } }
        Events.catalogueSearched(results: found)
    }
}
