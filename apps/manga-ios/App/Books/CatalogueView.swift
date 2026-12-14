import AkiAnalytics
import AkiManga
import SwiftUI

/// A page of a catalogue to open: its address, its name, and how to search the catalogue it belongs to.
struct CatalogueRef: Hashable {
    let url: String
    let name: String
    let search: String?
}

/// A catalogue of books: shelves to open and books to get. Getting one downloads it onto the shelf in the Books tab.
struct CatalogueView: View {
    let ref: CatalogueRef
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var feed: CatalogueFeed?
    @State private var items: [CatalogueItem] = []
    @State private var next: String?
    @State private var term = ""
    @State private var searched: String?
    @State private var failure: (title: String, message: String)?
    @State private var loadingMore = false
    @State private var problem: (title: String, message: String)?

    private var search: String? { feed?.search ?? ref.search }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                AkiBackHeader(title: searched.map { "“\($0)”" } ?? ref.name, subtitle: feed == nil ? nil : Copy.Books.shownCount(items.count), back: { dismiss() })
                if search != nil {
                    AkiInput(placeholder: Copy.Books.searchThisCatalogue, text: $term, icon: "search", onSubmit: { Task { await run() } }, onClear: { searched = nil; Task { await load(ref.url) } })
                }
                if let failure {
                    AkiEmptyState(title: failure.title, message: failure.message, action: (Copy.Home.tryAgain, { Task { await load(searched == nil ? ref.url : nil) } })).frame(minHeight: 260)
                } else if feed == nil {
                    AkiListSkeleton(rows: 5)
                } else if items.isEmpty {
                    AkiEmptyState(title: Copy.Library.nothingHere, message: Copy.Books.catalogueEmpty).frame(minHeight: 240)
                }
                LazyVStack(spacing: 12) {
                    ForEach(Array(items.enumerated()), id: \.offset) { _, item in CatalogueItemRow(item: item, search: search) }
                }
                if let next {
                    if loadingMore { AkiListSkeleton(rows: 2) } else { AkiButton(Copy.Home.showMore, fullWidth: true) { Task { await more(next) } } }
                }
            }
            .akiPage(narrow: true)
        }
        .underTabBar()
        .background(AkiBackdrop())
        .akiNoNavigationBar()
        .hidesTabBar()
        .analyticsScreen(.catalogue)
        .task { if feed == nil { await load(ref.url) } }
        .akiAlert(problem?.title ?? "", message: problem?.message, isPresented: Binding(get: { problem != nil }, set: { if !$0 { problem = nil } }))
    }

    private func load(_ url: String?) async {
        failure = nil
        guard let url else { return await run() }
        do {
            let found = try await model.engine.catalogueFeed(url: url)
            feed = found
            items = found.items
            next = found.next
        } catch { failure = describe(error, Copy.Books.couldNotLoadCatalogue) }
    }

    private func run() async {
        let words = term.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty, let search else { return }
        failure = nil
        feed = nil
        searched = words
        do {
            let found = try await model.engine.catalogueSearch(search: search, term: words)
            feed = found
            items = found.items
            next = found.next
            Events.catalogueSearched(results: found.items.count)
        } catch {
            feed = CatalogueFeed(title: "", items: [], next: nil, search: search)
            items = []
            failure = describe(error, Copy.Books.couldNotLoadCatalogue)
        }
    }

    private func more(_ url: String) async {
        loadingMore = true
        defer { loadingMore = false }
        do {
            let found = try await model.engine.catalogueFeed(url: url)
            items += found.items
            next = found.next
        } catch { problem = describe(error, Copy.Books.couldNotLoadMore) }
    }
}

/// One line of a catalogue: a book with a Download button, or a shelf that opens. Downloading a book puts it on the shelf in the Books tab.
struct CatalogueItemRow: View {
    let item: CatalogueItem
    let search: String?
    @Environment(AppModel.self) private var model
    @State private var getting = false
    @State private var got = false
    @State private var problem: (title: String, message: String)?

    var body: some View {
        Group {
            if let get = item.get {
                AkiListCard(thumbnail: item.cover, label: item.author ?? "", title: item.title) {
                    if got {
                        AkiBadge(Copy.Books.inYourLibrary, icon: "tick")
                    } else if getting {
                        AkiSpinner().accessibilityLabel(Copy.Series.downloading)
                    } else {
                        AkiButton(Copy.Series.download, variant: .primary, size: .small) { Task { await fetch(get) } }.accessibilityLabel(Copy.Books.downloadTitle(item.title))
                    }
                }
            } else if let open = item.open {
                AkiLink(value: CatalogueRef(url: open, name: item.title, search: search)) {
                    AkiListCard(thumbnail: item.cover, label: item.author ?? Copy.Books.openItem, title: item.title) { AkiIcon("forward", size: 13, tone: .muted) }
                }
            }
        }
        .akiAlert(problem?.title ?? "", message: problem?.message, isPresented: Binding(get: { problem != nil }, set: { if !$0 { problem = nil } }))
    }

    private func fetch(_ url: String) async {
        getting = true
        defer { getting = false }
        do {
            _ = try await model.engine.getBook(url: url)
            Events.bookAdded(via: .catalogue, ok: true)
            got = true
            akiAnnounce(Copy.Books.isInLibrary(item.title))
        } catch {
            Events.bookAdded(via: .catalogue, ok: false)
            problem = describe(error, Copy.Books.couldNotDownload)
        }
    }
}
