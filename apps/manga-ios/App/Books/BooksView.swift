import AkiAnalytics
import AkiManga
import SwiftUI
import UniformTypeIdentifiers

extension BookInfo: @retroactive Identifiable {}

/// The books on this device: add one from Files, pick one up where you left it.
struct BooksView: View {
    #if DEBUG
    nonisolated(unsafe) private static var openedByArgument = false
    #endif
    @Environment(AppModel.self) private var model

    private enum Sheet: Identifiable {
        case categories, sort(BookInfo), assign([BookInfo]), details(BookInfo)

        var id: String {
            switch self {
            case .categories: "categories"
            case .sort(let book): "sort-\(book.id)"
            case .assign: "assign"
            case .details(let book): "details-\(book.id)"
            }
        }
    }
    @State private var books: [BookInfo] = []
    @State private var importing = false
    /// What is being added now, for the line under the title.
    @State private var adding: (done: Int, total: Int)?
    @State private var problem: (title: String, message: String)?
    @State private var reading: BookInfo?
    /// Where the open book was chosen (`shelf` or `detail`), for the reports.
    @State private var readingFrom = AnalyticsBookOpenFrom.shelf
    @State private var removing: BookInfo?
    @State private var categories: [CategoryInfo] = []
    /// -1 is every category, -2 the books on none.
    @State private var category: Int64 = -1
    /// The book whose categories are being changed, and the one a cover picture is being chosen for.
    @State private var coverFor: BookInfo?
    @State private var choosingCover = false
    @State private var filter = BookFilter.all
    @State private var searching = false
    @State private var words = ""
    @State private var selecting = false
    @State private var picked: Set<String> = []
    /// The sheet that is open: the categories, or one for a book or for the books picked.
    @State private var sheet: Sheet?
    @State private var detailMarks: [BookHighlight] = []
    @State private var removingPicked: [BookInfo] = []
    /// Two columns on a phone; as many as fit on a wider screen.
    private let columns = [GridItem(.adaptive(minimum: 150, maximum: 175), spacing: 14, alignment: .top)]

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    AkiHeader(title: model.prefs.readerKind == .books ? Copy.Home.library : Copy.Home.books, subtitle: subtitle) {
                        AkiGlassGroup(spacing: 10) {
                            HStack(spacing: 10) {
                                AkiMenu(symbol: "filter", label: Copy.Library.sortAndFilter, items: sortItems)
                                AkiMenu(symbol: "more", label: Copy.Books.more, items: moreItems)
                                AkiIconButton(symbol: "add", label: Copy.Books.addBooks, tint: Aki.primary) { importing = true }
                            }
                        }
                    }
                    if searching {
                        AkiInput(placeholder: Copy.Books.searchYourBooks, text: $words, icon: "search", onClear: { words = "" })
                    }
                    if !categories.isEmpty && !books.isEmpty {
                        AkiChips(items: [(Int64(-1), Copy.Home.all)] + categories.map { ($0.id, "\($0.name) \($0.books)") } + [(Int64(-2), Copy.Library.noCategory)], selection: $category)
                    }
                    if books.isEmpty {
                        AkiEmptyState(title: Copy.Books.noBooksTitle, message: Copy.Books.noBooksMessage, action: (Copy.Books.addBooks, { importing = true }), secondary: (Copy.Library.receiveFromFriend, { model.sharing = SharePresented(item: nil) })).frame(minHeight: 380)
                    } else {
                        if shown.isEmpty {
                            AkiEmptyState(title: Copy.Library.nothingHere, message: category == -2 ? Copy.Books.everyBookInCategory : Copy.Books.noBooksInCategory).frame(minHeight: 260)
                        }
                        LazyVGrid(columns: columns, spacing: 22) {
                            ForEach(shown, id: \.id) { book in
                                AkiTap(action: { if selecting { toggle(book) } else { readingFrom = .shelf; reading = book } }) {
                                    AkiBookCard(title: book.title, author: book.authors.first, cover: book.cover, subtitle: progressLine(book))
                                        .overlay(alignment: .topLeading) { if selecting { tick(picked.contains(book.id)) } }
                                }
                                .accessibilityAddTraits(selecting && picked.contains(book.id) ? .isSelected : [])
                                .akiContextMenu(selecting ? [] : menu(for: book))
                            }
                        }
                    }
                }
                .akiPage()
            }
            .underTabBar()
            .overlay(alignment: .bottom) { if selecting && !picked.isEmpty { selectionBar } }
            .background(AkiBackdrop())
            .akiNoNavigationBar()
        }
        .analyticsScreen(.booksShelf)
        .onAppear(perform: load)
        .onChange(of: model.booksRevision) { load() }
        #if DEBUG
        // `-openBook 2` opens the third book on the shelf, `-openBook Pride` the first whose title has that word, to drive the reader
        // from a script.
        .task {
            // Once: the tab appears again each time it is come back to, and the book must not open again with it.
            guard let which = UserDefaults.standard.string(forKey: "openBook"), !Self.openedByArgument else { return }
            Self.openedByArgument = true
            load()
            func pick() -> BookInfo? { Int(which).flatMap { books.indices.contains($0) ? books[$0] : nil } ?? books.first { $0.title.localizedCaseInsensitiveContains(which) } }
            for _ in 0..<20 where pick() == nil { try? await Task.sleep(for: .milliseconds(200)) }
            reading = pick()
        }
        #endif
        .onChange(of: model.addingBook, initial: true) { _, now in if now { model.addingBook = false; importing = true } }
        .akiFilesImporter(isPresented: $importing, types: [.epub], onPick: add)
        .akiSheet(item: $sheet) { sheet in
            switch sheet {
            case .categories: CategoriesSheet().onDisappear(perform: load)
            case .sort(let book): CategoryPicker(series: [], books: [book]).onDisappear(perform: load)
            case .assign(let chosen): CategoryPicker(series: [], books: chosen).onDisappear { load(); picked = []; selecting = false }
            case .details(let book): detailSheet(book)
            }
        }
        .akiPhotoPicker(isPresented: $choosingCover, width: 300) { jpeg in
            if let book = coverFor { try? model.engine.setBookCustomCover(id: book.id, jpeg: jpeg) }
            load()
        }
        .akiFullScreen(item: $reading, onDismiss: load) { book in BookReaderScreen(book: book, from: readingFrom) }
        .akiAlert(problem?.title ?? "", message: problem?.message, isPresented: Binding(get: { problem != nil }, set: { if !$0 { problem = nil } }))
        .akiConfirm(Copy.Books.deleteBooksQuestion(removingPicked.count), message: Copy.Books.deleteBooksMessage, confirm: removingPicked.count == 1 ? Copy.Books.deleteBook : Copy.Books.deleteBooks, isPresented: Binding(get: { !removingPicked.isEmpty }, set: { if !$0 { removingPicked = [] } })) {
            for book in removingPicked {
                try? model.engine.removeBook(id: book.id)
                Events.bookRemoved()
            }
            removingPicked = []; picked = []; selecting = false
            load()
        }
        .akiConfirm(Copy.Books.deleteBookQuestion(removing?.title ?? ""), message: Copy.Books.deleteBookMessage, confirm: Copy.Books.deleteBook, isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } })) {
            if let removing {
                try? model.engine.removeBook(id: removing.id)
                Events.bookRemoved()
            }
            load()
        }
    }

    private var subtitle: String {
        if let adding { return Copy.Books.addingProgress(adding.done + 1, adding.total) }
        return Copy.Library.bookCount(books.count)
    }

    private var shown: [BookInfo] {
        shelf(books, sort: model.prefs.bookSort, reversed: model.prefs.bookReversed, filter: filter, category: category, words: words)
    }

    private var sortItems: [AkiMenuItem] {
        BookSort.allCases.map { option in AkiMenuItem(title: option.label, icon: "order", isSelected: option == model.prefs.bookSort) { model.prefs.bookSort = option } }
            + [AkiMenuItem(title: Copy.Library.reverseOrder, icon: "swap", isSelected: model.prefs.bookReversed) { model.prefs.bookReversed.toggle() }]
            + BookFilter.allCases.map { option in AkiMenuItem(title: option.label, icon: "filter", isSelected: option == filter) { filter = option } }
    }

    private var moreItems: [AkiMenuItem] {
        [AkiMenuItem(title: searching ? Copy.Books.hideSearch : Copy.Books.searchBooks, icon: "search") { searching.toggle(); if !searching { words = "" } },
         AkiMenuItem(title: selecting ? Copy.Library.doneSelecting : Copy.Books.selectBooks, icon: "check") { selecting.toggle(); picked = [] },
         AkiMenuItem(title: Copy.Library.editCategories, icon: "folder") { sheet = .categories },
         AkiMenuItem(title: Copy.Library.receiveFromFriend, icon: "share") { model.sharing = SharePresented(item: nil) }]
    }

    private func toggle(_ book: BookInfo) {
        if !picked.insert(book.id).inserted { picked.remove(book.id) }
    }

    private func tick(_ on: Bool) -> some View {
        AkiIcon(on ? "check-solid" : "check", size: 22, tone: on ? .onPrimary : .onMedia)
            .padding(6)
            .background(on ? Aki.primary : Aki.scrim, in: Circle())
            .padding(8)
    }

    /// What can be done to the books picked: put them on categories, mark them finished or not started, remove them.
    private var selectionBar: some View {
        let chosen = books.filter { picked.contains($0.id) }
        return AkiGlassGroup(spacing: 12) {
            HStack(spacing: 12) {
                AkiIconButton(symbol: "folder", label: Copy.Library.changeCategories) { sheet = .assign(chosen) }
                AkiIconButton(symbol: "check", label: Copy.Books.markFinished) { for book in chosen { try? model.engine.finishBook(id: book.id) }; picked = []; selecting = false; load() }
                AkiIconButton(symbol: "restore", label: Copy.Books.markNotStarted) { for book in chosen { try? model.engine.resetBook(id: book.id) }; picked = []; selecting = false; load() }
                AkiIconButton(symbol: "trash", label: Copy.Books.deleteBooks, tint: Aki.destructive) { removingPicked = chosen }
            }
        }
        .padding(.bottom, 112)
    }

    private func detailSheet(_ book: BookInfo) -> some View {
        BookDetailSheet(
            book: book, marks: detailMarks,
            read: { sheet = nil; readingFrom = .detail; reading = book },
            finish: { try? model.engine.finishBook(id: book.id); sheet = nil; load() },
            reset: { try? model.engine.resetBook(id: book.id); sheet = nil; load() },
            categories: { sheet = .sort(book) },
            share: { sheet = nil; model.sharing = SharePresented(item: .book(book)) },
            chooseCover: { sheet = nil; coverFor = book; choosingCover = true },
            ownCover: { try? model.engine.clearBookCustomCover(id: book.id); sheet = nil; load() },
            remove: { sheet = nil; removing = book }
        )
    }

    private func menu(for book: BookInfo) -> [AkiMenuItem] {
        var items = [AkiMenuItem(title: Copy.Books.showDetails, icon: "list") { detailMarks = (try? model.engine.bookMarks(book: book.id)) ?? []; sheet = .details(book) },
                     AkiMenuItem(title: Copy.Books.shareBook, icon: "share") { model.sharing = SharePresented(item: .book(book)) },
                     AkiMenuItem(title: Copy.Library.changeCategories, icon: "folder") { sheet = .sort(book) },
                     AkiMenuItem(title: Copy.Books.chooseCoverPicture, icon: "image") { coverFor = book; choosingCover = true }]
        if book.customCover {
            items.append(AkiMenuItem(title: Copy.Books.useOwnCover, icon: "restore") { try? model.engine.clearBookCustomCover(id: book.id); load() })
        }
        items.append(AkiMenuItem(title: Copy.Books.deleteBook, icon: "trash", destructive: true) { removing = book })
        return items
    }

    private func progressLine(_ book: BookInfo) -> String {
        if book.finished { return Copy.Library.finished }
        if book.openedMs == nil { return Copy.Books.new }
        return bookPercent(book.progress)
    }

    private func load() {
        let engine = model.engine
        Task {
            let found = await Task.detached { (try? engine.books()) ?? [] }.value
            if found != books { books = found }
            categories = (try? engine.categories()) ?? []
            if category >= 0 && !categories.contains(where: { $0.id == category }) || category == -2 && categories.isEmpty { category = -1 }
        }
    }

    /// Adds the files one after another, each off the main thread; a book that cannot be read says why and the rest go on.
    private func add(_ files: [URL]) {
        guard !files.isEmpty else { return }
        let engine = model.engine
        adding = (0, files.count)
        Task {
            var failures: [String] = []
            for (index, file) in files.enumerated() {
                adding = (index, files.count)
                let result = await Task.detached { Result { try engine.importBook(path: file.path) } }.value
                Events.bookAdded(via: .file, ok: (try? result.get()) != nil)
                if case .failure(let error) = result { failures.append("\(file.deletingPathExtension().lastPathComponent): \(describe(error).message)") }
                try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
            }
            adding = nil
            load()
            if !failures.isEmpty {
                problem = (Copy.Books.couldNotAddBooks(failures.count), failures.joined(separator: "\n"))
            }
        }
    }
}

/// Opens the book and shows it, or says why it cannot be shown.
struct BookReaderScreen: View {
    let book: BookInfo
    /// Where the book was chosen (`shelf`, `highlights` or `detail`), for the reports.
    var from = AnalyticsBookOpenFrom.shelf
    @Environment(AppModel.self) private var app
    @State private var model: BookModel?
    @State private var failure: String?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Group {
            if let model {
                BookReaderView(model: model, close: { dismiss() })
            } else if let failure {
                AkiEmptyState(title: Copy.Books.couldNotOpenBook, message: failure, action: (Copy.Books.close, { dismiss() }))
            } else {
                AkiOpeningLoader(label: book.title)
            }
        }
        .task {
            guard model == nil else { return }
            let prefs = app.prefs
            #if DEBUG
            // `-bookInk YES`, `-bookWarmth always`, `-bookBrightness 0.1`, `-bookTheme ink`, `-bookScroll YES`: the reader's comfort settings, from a script.
            let defaults = UserDefaults.standard
            if defaults.object(forKey: "bookInk") != nil { prefs.bookStyle.ink = defaults.bool(forKey: "bookInk") }
            if let warmth = defaults.string(forKey: "bookWarmth").flatMap(BookWarmth.init(rawValue:)) { prefs.bookStyle.warmth = warmth }
            if defaults.object(forKey: "bookScroll") != nil { prefs.bookStyle.scroll = defaults.bool(forKey: "bookScroll") }
            if defaults.object(forKey: "bookBrightness") != nil { prefs.bookStyle.brightness = defaults.double(forKey: "bookBrightness") }
            if let theme = defaults.string(forKey: "bookTheme").flatMap(BookTheme.init(rawValue:)) { prefs.bookStyle.theme = theme }
            #endif
            do {
                model = try await BookModel.open(book, engine: app.engine, style: prefs.bookStyle, invertTaps: prefs.invertTaps, saveStyle: { prefs.bookStyle = $0 })
                Events.bookOpened(from: from, resumed: book.progress > 0)
            } catch { failure = describe(error).message }
        }
    }
}
