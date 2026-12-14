import AkiAnalytics
import AkiManga
import ImageIO
import Observation
import SwiftUI

/// One open book: where the person is, how its chapters are set in type, and what the reader's screen shows.
///
/// A chapter is read and set in type when it is needed, on a background queue, and only the chapters around the current one are
/// kept: a long book costs what a few chapters cost.
@MainActor @Observable
final class BookModel: BookPaging {
    var info: BookInfo
    let contents: [BookEntry]
    /// What each chapter is (cover, front matter, the book, what follows it), and where the book itself starts.
    let sections: [BookSection]
    let start: Int
    let chapterCount: Int
    let reader: BookReader
    let engine: Engine
    private let sizes: [UInt64]
    private let saveStyle: (BookStyle) -> Void
    private let invertTaps: Bool

    var style: BookStyle {
        didSet {
            guard style != oldValue else { return }
            saveStyle(style)
            noteStyleChanges(from: oldValue)
            // Pages and scrolling show the same pages: changing between them keeps the place, and nothing is set in type again.
            if style.scroll != oldValue.scroll, let place {
                jumps += 1
                jump = BookJump(id: jumps, place: place)
            }
            if style.affectsType != oldValue.affectsType { typeChanged() }
        }
    }

    /// The page being read, once the book has opened.
    private(set) var place: BookPlace?
    /// What the pager shows now, when it should rather than wait to be turned.
    private(set) var jump: BookJump?
    var chromeVisible = false
    /// How far through the book, 0 to 1; the slider moves it and lifting the finger goes there.
    var progress: Double = 0
    var failure: (title: String, message: String)?
    /// A link to a web page, waiting for the person to say whether to leave the app.
    var externalLink: URL?
    /// Where the person was before following a link inside the book: the way back.
    var trail: [Spot] = []
    var systemDark = false
    /// The reader's highlights, in reading order.
    var marks: [BookHighlight] { didSet { overlaysChanged() } }
    /// The words selected now, while a long press or the handles are at work.
    var selection: BookSpan? { didSet { overlaysChanged() } }
    /// The words a search found, shown until the page is turned.
    var found: BookSpan? { didSet { overlaysChanged() } }
    @ObservationIgnored var foundPage: BookPlace?
    /// Reading aloud: off, or going on with the page following the voice, or going on with the person turned away from the page being read
    /// (the page stays where they put it, until they come back to the page being read).
    enum Follow {
        case off
        case following(BookListener)
        case turnedAway(BookListener)
    }
    var follow = Follow.off
    /// The reading aloud that goes on, if any.
    var listener: BookListener? {
        switch follow {
        case .off: nil
        case .following(let listener), .turnedAway(let listener): listener
        }
    }
    /// What reading aloud needs from the app: the models and the person's settings, given by the reader's screen.
    @ObservationIgnored var speech: (readAloud: ReadAloudModel, prefs: Preferences)?
    var speaking: BookSpan? { didSet { overlaysChanged() } }
    /// A highlight whose note is being written.
    var noteDraft: NoteDraft?
    /// A footnote shown in a card.
    var footnote: Footnote?
    private(set) var screen = CGSize.zero
    private(set) var safe = UIEdgeInsets.zero

    @ObservationIgnored var layouts: [Int: ChapterLayout] = [:]
    @ObservationIgnored private var building: Set<Int> = []
    @ObservationIgnored private let fontBank = BookFontBank()
    @ObservationIgnored private var generation = 0
    @ObservationIgnored private var jumps = 0
    /// The place the page last moved to because the voice did, so that is not taken for the person turning.
    @ObservationIgnored var speechTurn: BookPlace?
    @ObservationIgnored private var wanted: (spot: Spot, forward: Bool, animated: Bool)?
    @ObservationIgnored private var restyle: Task<Void, Never>?
    /// The text settings changed lately, reported together once the person stops (a slider moves through many values).
    @ObservationIgnored private var styleChanges: Set<AnalyticsBookStyleSetting> = []
    @ObservationIgnored private var styleReport: Task<Void, Never>?
    @ObservationIgnored private var reportedFinish = false
    /// When reading aloud started, for how long it went on.
    @ObservationIgnored var listenStarted = Date()
    @ObservationIgnored private let pictures = NSCache<NSString, CGImage>()
    @ObservationIgnored private var loadingPictures: Set<String> = []
    /// Pictures that could not be read, so a page redrawn does not try them again.
    @ObservationIgnored private var brokenPictures: Set<String> = []

    /// A place in the book that is not yet a page: the chapter, and either a position, an id or how far through it.
    struct Spot: Equatable {
        var chapter: Int
        var offset: Int?
        var anchor: String?
        var fraction: Double?
        /// How long a stretch from `offset` to mark as found.
        var highlight: Int?
        /// The voice reading aloud moved on: the page follows it.
        var speech = false
    }

    /// Opens the book, off the main thread: reading its contents can take a moment for a large one.
    static func open(_ info: BookInfo, engine: Engine, style: BookStyle, invertTaps: Bool, saveStyle: @escaping (BookStyle) -> Void) async throws -> BookModel {
        let (reader, contents, sizes, marks, sections, start) = try await Task.detached(priority: .userInitiated) {
            let reader = try engine.openBook(id: info.id)
            return (reader, reader.contents(), reader.chapterSizes(), (try? engine.bookMarks(book: info.id)) ?? [], reader.sections(), Int(reader.startChapter()))
        }.value
        return BookModel(info: info, engine: engine, reader: reader, contents: contents, sizes: sizes, marks: marks, sections: sections, start: start, style: style, invertTaps: invertTaps, saveStyle: saveStyle)
    }

    private init(info: BookInfo, engine: Engine, reader: BookReader, contents: [BookEntry], sizes: [UInt64], marks: [BookHighlight], sections: [BookSection], start: Int, style: BookStyle, invertTaps: Bool, saveStyle: @escaping (BookStyle) -> Void) {
        self.info = info
        self.marks = marks
        self.engine = engine
        self.reader = reader
        self.contents = contents
        self.sizes = sizes
        self.sections = sections
        self.start = start
        chapterCount = sizes.count
        self.style = style
        self.saveStyle = saveStyle
        self.invertTaps = invertTaps != info.rtl
        progress = info.progress
        pictures.totalCostLimit = 40 * 1024 * 1024
    }

    /// Remembers which text settings changed, and reports each once, a second after the last change.
    private func noteStyleChanges(from old: BookStyle) {
        if style.size != old.size { styleChanges.insert(.size) }
        if style.font != old.font { styleChanges.insert(.font) }
        if style.margin != old.margin { styleChanges.insert(.margins) }
        if style.theme != old.theme { styleChanges.insert(.theme) }
        if style.lineSpacing != old.lineSpacing { styleChanges.insert(.spacing) }
        if style.justify != old.justify { styleChanges.insert(.justify) }
        guard !styleChanges.isEmpty else { return }
        styleReport?.cancel()
        styleReport = Task { [weak self] in
            try? await Task.sleep(for: .seconds(1))
            guard !Task.isCancelled, let self else { return }
            for setting in styleChanges.sorted(by: { $0.rawValue < $1.rawValue }) { Events.bookStyleChanged(setting: setting) }
            styleChanges = []
        }
    }

    // MARK: BookPaging

    var theme: BookTheme { style.theme.resolved(dark: systemDark) }
    var rightToLeft: Bool { info.rtl }
    var pageInsets: UIEdgeInsets {
        var insets = BookGeometry.insets(width: screen.width, safe: safe, margin: style.margin, typeSize: style.size)
        // A scrolled book has no foot line: the page runs on into the next.
        if style.scroll { insets.top = 0; insets.bottom = 0 }
        return insets
    }
    var scrolling: Bool { style.scroll }

    func peek(chapter: Int) -> ChapterLayout? { layouts[chapter] }

    func layout(chapter: Int) -> ChapterLayout? {
        if let layout = layouts[chapter] { return layout }
        // While the page being opened is still being set in type, the chapters beside it wait: they would take the processors and
        // the first page would come later. They are made as soon as it is shown, and when a page asks for one then.
        if let wanted, wanted.spot.chapter != chapter { return nil }
        build(chapter)
        return nil
    }

    func footer(for place: BookPlace, of layout: ChapterLayout) -> (title: String, number: String) {
        let entry = contents.first { Int($0.chapter) == place.chapter && $0.anchor == nil } ?? contents.last { Int($0.chapter) <= place.chapter }
        return (entry?.title ?? info.title, "\(place.page + 1) / \(layout.count)")
    }

    func picture(path: String, width: CGFloat, ready: @escaping @MainActor @Sendable () -> Void) -> CGImage? {
        let pixels = Int((width * Aki.screenScale).rounded())
        let key = "\(path)|\(pixels)"
        if let found = pictures.object(forKey: key as NSString) { return found }
        guard !brokenPictures.contains(key), loadingPictures.insert(key).inserted else { return nil }
        let reader = reader
        Task.detached(priority: .userInitiated) {
            let image = (try? reader.resource(path: path)).flatMap { data -> CGImage? in
                guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
                let options: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: max(pixels, 64)]
                return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
            }
            await MainActor.run {
                self.loadingPictures.remove(key)
                guard let image else {
                    self.brokenPictures.insert(key)
                    return
                }
                self.pictures.setObject(image, forKey: key as NSString, cost: image.bytesPerRow * image.height)
                ready()
            }
        }
        return nil
    }

    func turned(to place: BookPlace) {
        if case .following(let listener) = follow, place != self.place, place != speechTurn { follow = .turnedAway(listener) }
        self.place = place
        if selection != nil { selection = nil }
        if found != nil, foundPage != place { found = nil }
        // A page counted from the end waits for its chapter to be set in type.
        guard let layout = layouts[place.chapter], place.page >= 0 else { return }
        progress = progress(of: place, in: layout)
        let finished = place.chapter == chapterCount - 1 && place.page >= layout.count - 1
        engine.saveBookPositionQuietly(id: info.id, chapter: place.chapter, offset: layout.start(of: place.page), progress: progress, finished: finished)
        if finished, !info.finished, !reportedFinish {
            reportedFinish = true
            Events.bookFinished()
        }
        // The chapters around this one are made ready before they are needed; the ones far away are let go.
        if place.page >= layout.count - 3 { build(place.chapter + 1) }
        if place.page <= 2 { build(place.chapter - 1) }
        for chapter in layouts.keys where abs(chapter - place.chapter) > (style.scroll ? 6 : 2) { layouts[chapter] = nil }
    }

    func tapped(_ zone: BookTapZone, link: String?, isNote: Bool, word: BookSpan?) {
        if let link { return follow(link, isNote: isNote) }
        // While it reads aloud, a tap on a word in the middle of the page reads on from there.
        if listener != nil, zone == .middle, let word { return read(from: word) }
        switch zone {
        case .middle:
            if style.ink { chromeVisible.toggle() } else { withAnimation(.snappy(duration: 0.25)) { chromeVisible.toggle() } }
        case .back: turn(by: invertTaps ? 1 : -1)
        case .forward: turn(by: invertTaps ? -1 : 1)
        }
    }

    // MARK: Opening and moving

    /// Tells the book how big the screen is; sets the first page when it is known.
    func resize(_ size: CGSize, safe: UIEdgeInsets) {
        guard size.width > 0, size != screen || safe != self.safe else { return }
        let first = screen == .zero
        screen = size
        self.safe = safe
        if first {
            // A book never read is opened where the book itself starts, past the cover, the copyright page and the dedication.
            let fresh = info.openedMs == nil && info.chapter == 0 && info.offset == 0
            go(to: Spot(chapter: fresh ? start : min(Int(info.chapter), max(chapterCount - 1, 0)), offset: fresh ? 0 : Int(info.offset)), forward: true, animated: false)
        } else {
            typeChanged()
        }
    }

    /// Goes to a place in the book: at once if its chapter is ready, when it is if not.
    func go(to spot: Spot, forward: Bool = true, animated: Bool = false) {
        wanted = (spot, forward, animated)
        if let layout = layouts[spot.chapter] { arrive(layout) } else { build(spot.chapter) }
    }

    private func arrive(_ layout: ChapterLayout) {
        guard let (spot, forward, animated) = wanted, spot.chapter == layout.index else { return }
        wanted = nil
        let page: Int
        if let anchor = spot.anchor, let offset = layout.offset(of: anchor) {
            page = layout.page(containing: offset)
        } else if let offset = spot.offset {
            page = layout.page(containing: offset)
        } else if let fraction = spot.fraction {
            page = min(Int(fraction * Double(layout.count)), layout.count - 1)
        } else {
            page = 0
        }
        let target = BookPlace(chapter: layout.index, page: page)
        if spot.speech { speechTurn = target }
        if let length = spot.highlight, let offset = spot.offset {
            found = BookSpan(chapter: layout.index, start: offset, end: offset + length)
            foundPage = target
        }
        jumps += 1
        jump = BookJump(id: jumps, place: target, forward: forward, animated: animated)
        turned(to: target)
    }

    /// Turns the page by one, across chapter ends.
    private func turn(by step: Int) {
        guard let place, place.page >= 0, let layout = layouts[place.chapter] else { return }
        let page = place.page + step
        if page >= 0, page < layout.count {
            move(to: BookPlace(chapter: place.chapter, page: page), forward: step > 0)
        } else if step > 0, place.chapter + 1 < chapterCount {
            go(to: Spot(chapter: place.chapter + 1, offset: 0), forward: true, animated: !style.ink)
        } else if step < 0, place.chapter > 0 {
            go(to: Spot(chapter: place.chapter - 1, offset: nil, fraction: 1), forward: false, animated: !style.ink)
        }
    }

    func turnPage(forward: Bool) { turn(by: forward ? 1 : -1) }

    private func move(to target: BookPlace, forward: Bool) {
        jumps += 1
        jump = BookJump(id: jumps, place: target, forward: forward, animated: !style.ink)
        turned(to: target)
    }

    /// Goes to a place the slider or the contents named: how far through the book, or an entry.
    func go(toProgress fraction: Double) {
        let total = Double(sizes.reduce(0, +))
        guard total > 0 else { return go(to: Spot(chapter: Int(fraction * Double(chapterCount)).clamped(to: 0..<chapterCount), offset: 0)) }
        var before = 0.0
        for (chapter, size) in sizes.enumerated() {
            let share = Double(size) / total
            if fraction <= before + share || chapter == sizes.count - 1 {
                let inside = share > 0 ? (fraction - before) / share : 0
                return go(to: Spot(chapter: chapter, offset: nil, fraction: min(max(inside, 0), 1)), forward: chapter >= (place?.chapter ?? 0))
            }
            before += share
        }
    }

    func open(_ entry: BookEntry) {
        trail = []
        go(to: Spot(chapter: Int(entry.chapter), offset: entry.anchor == nil ? 0 : nil, anchor: entry.anchor), forward: Int(entry.chapter) >= (place?.chapter ?? 0))
    }

    private func follow(_ link: String, isNote: Bool) {
        if let url = URL(string: link), url.scheme == "http" || url.scheme == "https" {
            externalLink = url
            return
        }
        let reader = reader
        Task {
            // Finding where a link goes can mean reading a large file: not on the main thread.
            // A footnote's number shows the note in a card; any other link goes where it points.
            if isNote, let text = await Task.detached(priority: .userInitiated, operation: { reader.note(link: link) }).value {
                footnote = Footnote(text: text, link: link)
                return
            }
            await follow(inBook: link)
        }
    }

    /// Goes where a link in the book goes, with a way back.
    func follow(inBook link: String) async {
        let reader = reader
        guard let target = await Task.detached(priority: .userInitiated, operation: { reader.target(link: link) }).value else { return }
        if let place, let layout = layouts[place.chapter] { trail.append(Spot(chapter: place.chapter, offset: layout.start(of: place.page))) }
        go(to: Spot(chapter: Int(target.chapter), offset: target.anchor == nil ? 0 : nil, anchor: target.anchor), forward: true, animated: false)
    }

    /// Back to where the person was before a link inside the book took them away.
    func goBack() {
        guard let spot = trail.popLast() else { return }
        go(to: spot, forward: false, animated: false)
    }

    // MARK: Setting type

    /// Sets the chapter in type on a background queue. The pages are told when it is done.
    private func build(_ chapter: Int) {
        guard chapter >= 0, chapter < chapterCount, screen != .zero, layouts[chapter] == nil, building.insert(chapter).inserted else { return }
        let typesetter = ChapterTypesetter(
            style: style,
            size: BookGeometry.textSize(screen: screen, safe: safe, margin: style.margin, typeSize: style.size),
            language: info.language,
            pictureSize: { [reader] path in
                guard let data = try? reader.resource(path: path), let source = CGImageSourceCreateWithData(data as CFData, nil),
                      let found = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
                      let width = found[kCGImagePropertyPixelWidth] as? CGFloat, let height = found[kCGImagePropertyPixelHeight] as? CGFloat else { return nil }
                return CGSize(width: width, height: height)
            },
            fonts: style.bookFonts ? fontBank : nil
        )
        let reader = reader
        let made = generation
        let bank = fontBank
        Task.detached(priority: .userInitiated) {
            let content = (try? reader.chapter(index: UInt32(chapter))) ?? Self.unreadable
            for face in content.fonts where bank.needs(face) { bank.add(face, data: try? reader.resource(path: face.path)) }
            let layout = typesetter.layout(index: chapter, chapter: content)
            await MainActor.run { self.finished(layout, generation: made) }
        }
    }

    private func finished(_ layout: ChapterLayout, generation made: Int) {
        guard made == generation else { return }
        building.remove(layout.index)
        layouts[layout.index] = layout
        NotificationCenter.default.post(name: .bookLayoutReady, object: layout.index)
        arrive(layout)
        if let place, place.chapter == layout.index, place.page < 0 { turned(to: BookPlace(chapter: place.chapter, page: layout.count - 1)) }
    }

    /// Takes the place of a chapter that cannot be read, so the book still opens and turns.
    nonisolated private static let unreadable = BookChapter(
        blocks: [BookBlock(start: 0, kind: .text(runs: [BookRun(text: Copy.Books.partUnreadable, bold: false, italic: true, underline: false, strike: false, smallCaps: false, mono: false, shift: 0, size: 1, family: nil, link: nil)]), heading: 0, align: .center, left: 0, firstLine: 0, spaceBefore: 0, pageBreakBefore: false)],
        anchors: [],
        fonts: [],
        vertical: false
    )

    /// The type or the page changed: set the chapters again, a moment after the last change, and come back to the same words.
    private func typeChanged() {
        restyle?.cancel()
        restyle = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled, let self else { return }
            var spot = Spot(chapter: self.place?.chapter ?? 0, offset: 0)
            if let place = self.place, let layout = self.layouts[place.chapter] { spot.offset = layout.start(of: place.page) }
            self.generation += 1
            self.layouts = [:]
            self.building = []
            self.go(to: spot)
        }
    }

    private func progress(of place: BookPlace, in layout: ChapterLayout) -> Double {
        let total = Double(sizes.reduce(0, +))
        guard total > 0 else { return (Double(place.chapter) + Double(place.page) / Double(max(layout.count, 1))) / Double(max(chapterCount, 1)) }
        let before = Double(sizes.prefix(place.chapter).reduce(0, +))
        let inside = Double(sizes[place.chapter]) * Double(place.page) / Double(max(layout.count, 1))
        return min((before + inside) / total, 1)
    }
}

private extension Int {
    func clamped(to range: Range<Int>) -> Int { Swift.min(Swift.max(self, range.lowerBound), range.upperBound - 1) }
}

private extension Engine {
    /// The place is a convenience, not the book: failing to keep it must not interrupt reading.
    func saveBookPositionQuietly(id: String, chapter: Int, offset: Int, progress: Double, finished: Bool) {
        try? saveBookPosition(id: id, chapter: UInt32(chapter), offset: UInt32(max(offset, 0)), progress: progress, finished: finished)
    }
}
