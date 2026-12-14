import AkiAnalytics
import AkiManga
import SwiftUI

/// The first tab for someone who mostly reads books: where they left off, what they have not started, their shelves and the
/// catalogues they can get more from.
struct BooksHomeView: View {
    @Environment(AppModel.self) private var model
    @State private var books: [BookInfo] = []
    @State private var categories: [CategoryInfo] = []
    @State private var catalogues: [CatalogueInfo] = []
    @State private var loaded = false
    @State private var reading: BookInfo?
    @State private var highlights: [BookHighlightIn] = []
    /// Where the open book was chosen (`shelf` or `highlights`), for the reports.
    @State private var readingFrom = AnalyticsBookOpenFrom.shelf

    /// The book opened last that is not finished.
    private var current: BookInfo? {
        books.filter { !$0.finished && $0.openedMs != nil }.max { ($0.openedMs ?? 0) < ($1.openedMs ?? 0) }
    }

    private var unread: [BookInfo] { books.filter { $0.openedMs == nil }.sorted { $0.addedMs > $1.addedMs } }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 26) {
                    AkiHeader(title: Copy.Home.home, subtitle: books.isEmpty ? Copy.Books.yourReading : Copy.Library.bookCount(books.count)) {
                        AkiIconButton(symbol: "add", label: Copy.Books.addBooks, tint: Aki.primary) { model.tab = .books; model.addingBook = true }
                    }
                    if loaded && books.isEmpty {
                        AkiEmptyState(title: Copy.Library.libraryEmpty, message: Copy.Books.emptyLibraryMessage, action: (Copy.Books.addBooks, { model.tab = .books; model.addingBook = true }), secondary: (Copy.Books.findCatalogue, { model.tab = .browse })).frame(minHeight: 340)
                    }
                    if let current { continueCard(current) }
                    if !unread.isEmpty {
                        AkiShelf(title: Copy.Books.notStarted, subtitle: Copy.Books.addedNeverOpened) {
                            ForEach(unread.prefix(12), id: \.id) { book in poster(book, caption: book.authors.first) }
                        }
                    }
                    ForEach(categories.filter { shelf in books.contains { $0.categories.contains(shelf.id) } }, id: \.id) { shelf in
                        AkiShelf(title: shelf.name) {
                            ForEach(books.filter { $0.categories.contains(shelf.id) }, id: \.id) { book in poster(book, caption: progressLine(book)) }
                        }
                    }
                    if !highlights.isEmpty {
                        AkiSection(title: Copy.Books.recentHighlights) {
                            ForEach(highlights.prefix(3), id: \.highlight.id) { found in
                                AkiTap(action: { open(found) }) { highlightCard(found) }
                            }
                            AkiLink(value: HighlightsRoute()) { AkiButton(Copy.Books.showAllHighlights, icon: "forward", fullWidth: true, action: {}).allowsHitTesting(false) }
                        }
                    }
                    catalogueSection
                }
                .akiPage()
            }
            .underTabBar()
            .background(AkiBackdrop())
            .akiNoNavigationBar()
            .akiDestination(for: CatalogueRef.self) { CatalogueView(ref: $0) }
            .akiDestination(for: HighlightsRoute.self) { _ in HighlightsView(open: open) }
        }
        .analyticsScreen(.booksHome)
        .onAppear(perform: load)
        .akiFullScreen(item: $reading, onDismiss: load) { book in BookReaderScreen(book: book, from: readingFrom) }
    }

    private func continueCard(_ book: BookInfo) -> some View {
        AkiTap(action: { readingFrom = .shelf; reading = book }) {
            AkiCard(padding: 14) {
                HStack(spacing: 14) {
                    AkiImage(url: book.cover, placeholder: 1.5, fill: true)
                        .frame(width: 84)
                        .clipShape(RoundedRectangle(cornerRadius: Aki.thumbRadius, style: .continuous))
                    VStack(alignment: .leading, spacing: 8) {
                        AkiText(Copy.Home.continueReading, .eyebrow, tone: .muted)
                        AkiText(book.title, .heading, lines: 2)
                        if let author = book.authors.first { AkiText(author, .caption, tone: .muted, lines: 1) }
                        AkiProgressBar(fraction: book.progress)
                        AkiText(bookPercent(book.progress), .caption, tone: .muted, digits: true)
                    }
                    Spacer(minLength: 0)
                }
            }
        }
    }

    private func poster(_ book: BookInfo, caption: String?) -> some View {
        AkiTap(action: { readingFrom = .shelf; reading = book }) { AkiPoster(title: book.title, cover: book.cover, caption: caption) }
    }

    private func highlightCard(_ found: BookHighlightIn) -> some View {
        AkiCard(padding: 14) {
            VStack(alignment: .leading, spacing: 6) {
                AkiText("“\(found.highlight.quote)”", .body, lines: 3)
                if let note = found.highlight.note, !note.isEmpty { AkiText(note, .caption, tone: .muted, lines: 2) }
                AkiText(found.title, .captionStrong, tone: .muted, lines: 1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    /// Opens the book where the words are: its place is moved there first, then it is read as usual.
    private func open(_ found: BookHighlightIn) {
        guard let book = books.first(where: { $0.id == found.book }) else { return }
        try? model.engine.saveBookPosition(id: book.id, chapter: found.highlight.chapter, offset: found.highlight.start, progress: book.progress, finished: book.finished)
        readingFrom = .highlights
        reading = (try? model.engine.bookInfo(id: book.id)) ?? book
    }

    private func progressLine(_ book: BookInfo) -> String {
        if book.finished { return Copy.Library.finished }
        return book.openedMs == nil ? Copy.Books.new : bookPercent(book.progress)
    }

    @ViewBuilder private var catalogueSection: some View {
        AkiSection(title: Copy.Books.catalogues, footer: Copy.Books.catalogueFooter) {
            ForEach(catalogues, id: \.url) { catalogue in
                AkiLink(value: CatalogueRef(url: catalogue.url, name: catalogue.name, search: nil)) {
                    AkiRow(title: catalogue.name, subtitle: catalogue.url, icon: "book-solid", showsChevron: true)
                }
            }
            AkiButton(catalogues.isEmpty ? Copy.Books.addBookCatalogue : Copy.Books.manageCatalogues, icon: "add", fullWidth: true) { model.tab = .browse }
        }
    }

    private func load() {
        let engine = model.engine
        Task {
            books = await Task.detached { (try? engine.books()) ?? [] }.value
            categories = (try? engine.categories()) ?? []
            catalogues = (try? engine.catalogues()) ?? []
            highlights = (try? engine.recentHighlights(limit: 3)) ?? []
            loaded = true
        }
    }
}
