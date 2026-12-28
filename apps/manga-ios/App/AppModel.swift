import AkiAnalytics
import AkiManga
import Foundation
import Observation
import UIKit

@MainActor @Observable
final class AppModel {
    let engine: Engine
    let prefs = Preferences()
    let downloader: AutoDownloader
    let readAloud: ReadAloudModel
    /// An address to add as a repository, waiting for the person to confirm (a pasted link or an opened one).
    var pendingRepo: PendingRepo?
    /// The address of one source's file, waiting for the person to confirm.
    var pendingSource: PendingSource?
    /// Everything installed; `visibleSources` is what the person's content settings let through.
    var sources: [SourceInfo] = []
    var repos: [RepoInfo] = []
    var library: [LibraryEntry] = []
    /// The Updates screen's rows, read in one go with the library.
    var updates: [UpdateEntry] = []
    /// One library read at a time; a change that arrives during a read is remembered, to read again when it ends.
    private enum LibraryRead { case idle, loading, loadingAndChanged }
    private var libraryRead = LibraryRead.idle
    var tab: AppTab = .home { didSet { if tab != oldValue { Events.tabSelected(tab: AnalyticsTab(rawValue: "\(tab)") ?? .home) } } }
    /// Counts taps on the Home icon while Home is open and has something to undo (`homeDirty`). The Home screen is made again,
    /// so its search, filters and any series opened from it are gone and the dashboard shows. A clean Home is left alone.
    var homeResets = 0
    /// Set by the Home screen: a search, a filter or a series opened from it is showing.
    var homeDirty = false
    /// The tabs, with what the person mostly reads first.
    var tabs: [AppTab] { AppTab.order(for: prefs.readerKind) }
    /// Set to open the file picker on the Books tab (from the Sources screen).
    var addingBook = false
    /// The share screen while it is open, and what it was opened to send (nothing, when it was opened to receive).
    var sharing: SharePresented?
    /// The What's New sheet and the survey sheet, one at a time (see `startNotices`).
    var whatsNew: WhatsNewPresented?
    var survey: SurveyRun?
    private var noticesStart = Date()
    private var flagsSeen = false
    private var whatsNewWaiting = false
    /// What opening a file from another app did, to tell the person.
    var fileNotice: (title: String, message: String)?
    /// Bumped when a book arrives from outside the Books screen (from a friend), so the shelf reads it again.
    var booksRevision = 0
    /// Screens pushed over a tab that want the whole screen (a series page) hide the floating bar while shown.
    var barHiders = 0
    var tabBarHidden: Bool { barHiders > 0 }
    /// Bumped when a source's own settings change, so Discover asks it again.
    var settingsRevision = 0
    /// What the last start said about a demo repository, for the Sources screen.
    var note: String?

    init() {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("AkiManga")
        engine = try! Engine(dataDir: base.path)
        engine.setSessionKeeper(keeper: SessionKeychain())
        let prefs = prefs
        downloader = AutoDownloader(engine: engine, wifiOnly: { prefs.downloadOnWifiOnly })
        readAloud = ReadAloudModel(engine: engine, prefs: prefs)
        let neverOnboarded = prefs.readerKind == nil
        // Someone who already has sources or books is not asked what they read: they keep the app as it was.
        if prefs.readerKind == nil, !engine.sources().isEmpty || !((try? engine.repos()) ?? []).isEmpty || !((try? engine.books()) ?? []).isEmpty {
            prefs.readerKind = .manga
        }
        if let version = versionToMarkSeen(lastSeen: prefs.whatsNewSeen, isNewInstall: neverOnboarded && prefs.readerKind == nil, appVersion: Self.appVersion) { prefs.whatsNewSeen = version }
        tab = AppTab.order(for: prefs.readerKind).first ?? .home
        refresh()
        AppDelegate.refresh = { [weak self] in await self?.refreshLibrary(force: true, background: true) }
        AppDelegate.drain = { [weak self] in await self?.resumeDownloads() }
        AppDelegate.openUpdates = { [weak self] in
            Events.updateAlertOpened()
            self?.tab = .updates
        }
        Task {
            await updateSources()
            await refreshLibrary()
        }
        #if DEBUG
        // `-importBooks /folder` adds every EPUB in that folder to the shelf at start (the simulator can read the Mac's folders).
        if let folder = UserDefaults.standard.string(forKey: "importBooks") {
            let engine = engine
            for file in (try? FileManager.default.contentsOfDirectory(atPath: folder))?.sorted() ?? [] where file.hasSuffix(".epub") {
                _ = try? engine.importBook(path: "\(folder)/\(file)")
            }
        }
        if UserDefaults.standard.object(forKey: "openBook") != nil { tab = .books }
        // `-startTab manga` (home, library, books, updates, sources, browse, manga) opens on that tab, to look at each screen from a script.
        if let name = UserDefaults.standard.string(forKey: "startTab"), let found = AppTab.allCases.first(where: { "\($0)" == name }) { tab = found }
        // `-simulateBackground YES` runs once what iOS runs when it wakes the app in the background, a while after start.
        if UserDefaults.standard.bool(forKey: "simulateBackground") {
            Task { _ = await UpdateAlerts.requestPermission(); try? await Task.sleep(for: .seconds(6)); await refreshLibrary(force: true, background: true) }
        }
        // `-demoRepo http://127.0.0.1:8770/_demo/repo/` adds that repository and installs its `local` source at
        // start, so the app can be driven without any real site (see content/manga/demo-server.py).
        if let demo = UserDefaults.standard.string(forKey: "demoRepo") {
            Task { await installDemo(from: demo) }
        }
        #endif
    }

    static var appVersion: String { Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "" }

    /// Starts What's New and the surveys, once the SDK is running. Both wait until nothing else is on screen, and a survey waits for What's New.
    func startNotices() {
        noticesStart = Date()
        Analytics.surveyHandler = { [weak self] run in self?.queue(run) }
        Analytics.onFlags { [weak self] in self?.checkWhatsNew() }
    }

    private func checkWhatsNew() {
        flagsSeen = true
        guard !whatsNewWaiting else { return }
        let decision = decideWhatsNew(payload: Analytics.flagPayload("whats-new-ios"), appVersion: Self.appVersion, lastSeen: prefs.whatsNewSeen, lastMissingDay: prefs.whatsNewMissingDay, today: dayString())
        let shown: WhatsNewPresented
        switch decision {
        case .nothing: return
        case .new(let content, let version): shown = WhatsNewPresented(kind: .new, version: version, content: content)
        case .missing(let content, let version): shown = WhatsNewPresented(kind: .missing, version: version, content: content)
        }
        whatsNewWaiting = true
        Task {
            // A short pause, so the sheet does not jump up while the first screen is still drawing.
            try? await Task.sleep(for: .seconds(2))
            await waitUntilFree()
            // Remembered when shown: a swipe or the button, either way it has been seen.
            if shown.kind == .new { prefs.whatsNewSeen = shown.version } else { prefs.whatsNewMissingDay = dayString() }
            whatsNew = shown
            whatsNewWaiting = false
        }
    }

    private func queue(_ run: SurveyRun) {
        Task {
            // Wait a little for the flags, so What's New can go first.
            while !flagsSeen && Date().timeIntervalSince(noticesStart) < 10 { try? await Task.sleep(for: .seconds(1)) }
            while whatsNewWaiting || !isFree { try? await Task.sleep(for: .seconds(1)) }
            // The SDK may have stopped it while it waited (reports switched off).
            if !run.isClosed { survey = run }
        }
    }

    /// Nothing on top: the welcome screens are done, no sheet, alert or reader is up, no notice is showing, and the app is in front.
    private func waitUntilFree() async {
        while !isFree {
            try? await Task.sleep(for: .seconds(1))
        }
    }

    private var isFree: Bool {
        guard prefs.readerKind != nil, whatsNew == nil, survey == nil, pendingRepo == nil, pendingSource == nil, sharing == nil else { return false }
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.activationState == .foregroundActive }
        // Any sheet, alert or full-screen cover (the reader) is a presented controller over the root.
        return scene?.keyWindow?.rootViewController?.presentedViewController == nil && scene != nil
    }

    /// Re-reads what is installed (a few rows) at once, and the library off the main thread: it grows with the person's
    /// collection, and a screen must never wait for it.
    func refresh() {
        // Only a real change is published, so screens do not redraw for the same answer.
        let installed = engine.sources().filter { !$0.nsfw }.sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
        if installed != sources { sources = installed }
        let added = (try? engine.repos()) ?? []
        if added != repos { repos = added }
        reloadLibrary()
    }

    func readLibrary() async {
        let engine = engine
        let (library, updates) = await Task.detached(priority: .userInitiated) { ((try? engine.library()) ?? [], (try? engine.updates()) ?? []) }.value
        if library != self.library { self.library = library }
        if updates != self.updates { self.updates = updates }
    }

    private func reloadLibrary() {
        if libraryRead != .idle { return libraryRead = .loadingAndChanged }
        libraryRead = .loading
        Task {
            await readLibrary()
            let changed = libraryRead == .loadingAndChanged
            libraryRead = .idle
            if changed { reloadLibrary() }
        }
    }

    var visibleSources: [SourceInfo] {
        sources.filter { source in
            (prefs.languages.isEmpty || source.languages.isEmpty || !Set(source.languages).isDisjoint(with: prefs.languages))
        }
    }

    /// Opens the question a link or a pasted text asks (add a repository, or add a source). A bare address is a repository.
    /// `via` is how the link got here (`typed`, `button` or `deep_link`), for the reports.
    func propose(link text: String, via: AnalyticsSourceListVia = .typed) {
        func opened(_ kind: AnalyticsDeepLinkKind) { if via == .deepLink { Events.deepLinkOpened(kind: kind) } }
        switch readLink(text: text) {
        case .repository(let address, let source): pendingRepo = PendingRepo(address: address, source: source, via: via); opened(.sourceList)
        case .source(let address): pendingSource = PendingSource(address: address); opened(.other)
        case nil: opened(.other)
        }
    }

    /// Reports a source list added (or failing to be): `akidev` for our own list, `custom` for any other. The address itself is never sent.
    func reportRepoAdded(_ address: String, via: AnalyticsSourceListVia, ok: Bool, failure: Error? = nil) {
        Events.sourceListAdded(kind: address == Copy.Welcome.akidevSourcesLink ? .akidev : .custom, via: via, ok: ok, failure: failure.map { errorKind($0) })
    }

    func removeSource(_ id: String) {
        try? engine.removeSource(id: id)
        Events.sourceRemoved()
        refresh()
    }

    func removeRepo(_ base: String) {
        try? engine.removeRepo(base: base)
        Events.sourceListRemoved()
        refresh()
    }

    /// Adds the Akidev source list and installs all its sources in one go. If that fails, the usual add sheet opens so the person sees why.
    func installAkidevSources(link: String) async {
        var listIsIn = false
        var installed = 0
        let began = Date()
        do {
            let view = try await engine.addRepo(link: link)
            listIsIn = true
            reportRepoAdded(link, via: .button, ok: true)
            for source in view.sources where !source.nsfw && (source.state == .notInstalled || source.state == .updateAvailable) {
                _ = try await engine.installFromRepo(base: view.info.base, source: source.id)
                Events.sourceInstalled(via: .list, ok: true)
                installed += 1
            }
            Events.welcomeInstallDone(ok: true, installed: installed, wait: Int(Date().timeIntervalSince(began)))
            refresh()
        } catch {
            if error is CancellationError { return }
            Events.welcomeInstallDone(ok: false, installed: installed, wait: Int(Date().timeIntervalSince(began)))
            if listIsIn { Events.sourceInstalled(via: .list, ok: false, failure: errorKind(error)) }
            else { reportRepoAdded(link, via: .button, ok: false, failure: error) }
            refresh()
            propose(link: link, via: .button)
        }
    }

    /// Why a source is not working right now, by source id; cleared when it answers again.
    var sourceProblems: [String: String] = [:]
    /// Series the last refresh could not check, with why.
    var updateFailures: [UpdateFailure] = []
    var refreshing = false
    private var lastRefresh: Date?
    private var lastSourcesCheck: Date?

    /// Changes when a source is installed, removed or updated (not when the library changes).
    var sourcesKey: String { sources.map { "\($0.id)@\($0.version)" }.joined(separator: ",") + "#\(settingsRevision)" }

    func report(_ source: String, _ error: Error?) {
        sourceProblems[source] = error.map { describe($0, report: false).message }
    }

    /// Asks the sites for the chapters of saved series that are due (not asked in the last hour, a finished series not in
    /// the last day), four at a time. Skipped when done in the last half hour unless `force` is set (a pull or a tap),
    /// which asks about every series not asked in the last minute.
    ///
    /// New chapters the answers report are, when the person asked for them, announced (only when iOS woke the app in the
    /// background: with the app open the Updates tab already shows them) and queued for download.
    func refreshLibrary(force: Bool = false, background: Bool = false) async {
        if refreshing || (!force && (lastRefresh.map { Date.now.timeIntervalSince($0) < 1800 } ?? false)) { return }
        refreshing = true
        defer { refreshing = false }
        await readLibrary()
        let now = Int64(Date().timeIntervalSince1970 * 1000)
        let due = library.filter { entry in
            guard let checked = entry.checkedMs else { return true }
            let age = now - checked
            return force ? age > 60_000 : age > (entry.completed ? 86_400_000 : 3_600_000)
        }
        let engine = engine
        let adult = Set(sources.filter(\.nsfw).map(\.id))
        let results = await withTaskGroup(of: (LibraryEntry, Error?, NewChapters?).self) { group in
            func ask(_ entry: LibraryEntry) {
                group.addTask {
                    do {
                        let list = try await engine.chapters(source: entry.source, id: entry.id)
                        let fresh = Set(list.newIds)
                        let arrived = list.entries.filter { fresh.contains($0.id) }.reversed()
                        return (entry, nil, arrived.isEmpty ? nil : NewChapters(source: entry.source, series: entry.id, title: entry.title, adult: adult.contains(entry.source), chapters: Array(arrived)))
                    } catch {
                        try? engine.noteFailedCheck(source: entry.source, series: entry.id)
                        return (entry, error, nil)
                    }
                }
            }
            var waiting = due.makeIterator()
            for _ in 0..<4 { if let entry = waiting.next() { ask(entry) } }
            var all: [(LibraryEntry, Error?, NewChapters?)] = []
            for await result in group {
                all.append(result)
                if !Task.isCancelled, let entry = waiting.next() { ask(entry) }
            }
            return all
        }
        guard !Task.isCancelled else { return }
        if !results.isEmpty {
            let arrived = results.compactMap(\.2).reduce(0) { $0 + $1.chapters.count }
            Events.updatesRefreshed(new: arrived, ok: results.allSatisfy { $0.1 == nil })
        }
        // What failed before and was not asked this time stays on the list.
        let asked = Set(results.map { "\($0.0.source)/\($0.0.id)" })
        let stillFailing = updateFailures.filter { !asked.contains($0.key) }
        updateFailures = stillFailing + results.compactMap { entry, error, _ in error.map { UpdateFailure(key: "\(entry.source)/\(entry.id)", title: entry.title, source: name(of: entry.source), message: describe($0, report: false).message) } }
        // A source is "not working" when any of its series failed this time; one that is gone loses its mark.
        let failedSources = Set(results.filter { $0.1 != nil }.map(\.0.source))
        for source in Set(results.map(\.0.source)) { sourceProblems[source] = nil }
        for (entry, error, _) in results where error != nil && failedSources.contains(entry.source) { report(entry.source, error) }
        sourceProblems = sourceProblems.filter { problem in sources.contains { $0.id == problem.key } }
        if results.isEmpty || results.contains(where: { $0.1 == nil }) { lastRefresh = .now }
        refresh()
        let found = results.compactMap(\.2)
        guard !found.isEmpty else { return }
        if background && prefs.notifyUpdates { await UpdateAlerts.post(found) }
        if prefs.autoDownload {
            downloader.enqueue(found)
            await downloader.run()
            if downloader.hasWork { AppDelegate.scheduleDownloads() }
        }
    }

    /// Carries on with downloads that were cut short or waited for Wi-Fi.
    func resumeDownloads() async {
        guard prefs.autoDownload else { return }
        await downloader.run()
        if downloader.hasWork { AppDelegate.scheduleDownloads() }
    }

    /// Chapters not read, across the library: the Updates badge.
    var unreadTotal: Int { library.reduce(0) { $0 + Int($1.unread) } }

    func name(of source: String) -> String {
        sources.first { $0.id == source }?.name ?? source
    }

    /// Makes the installed sources follow the lists they came from (the engine updates what a list changed, installs what it
    /// gained and removes what it dropped). Quiet if there is nothing or no network. A check that is not `force`d (coming back
    /// to the app, opening the Sources tab) waits ten minutes after the last one that reached a list.
    func updateSources(force: Bool = true) async {
        let before = lastSourcesCheck
        if !force, let before, Date().timeIntervalSince(before) < 600 { return }
        lastSourcesCheck = Date()
        do {
            let updated = try await engine.updateSources()
            guard !updated.isEmpty else { return }
            Events.sourcesUpdated(count: updated.count)
            refresh()
        } catch {
            lastSourcesCheck = before
        }
    }

    #if DEBUG
    private func installDemo(from link: String) async {
        do {
            let view = try await engine.addRepo(link: link)
            // `-demoInstall a,b` installs several; the default is the demo server's `local`.
            let wanted = (UserDefaults.standard.string(forKey: "demoInstall") ?? "local").split(separator: ",").map(String.init)
            for id in wanted where !sources.contains(where: { $0.id == id }) {
                _ = try await engine.installFromRepo(base: view.info.base, source: id)
                refresh()
            }
            note = "Demo repository added from \(link)"
        } catch {
            note = "Demo repository failed: \(describe(error, report: false).message)"
        }
        refresh()
    }
    #endif
}

struct UpdateFailure: Identifiable {
    /// `source/series`, which also keeps two series with one title apart.
    let key: String
    let title: String
    let source: String
    let message: String
    var id: String { key }
}

struct PendingRepo: Identifiable {
    let address: String
    /// One of the repository's sources to install with it, when a link named one.
    let source: String?
    /// How the address arrived (`typed`, `button` or `deep_link`), for the reports.
    let via: AnalyticsSourceListVia
    var id: String { address }
}

struct PendingSource: Identifiable {
    let address: String
    var id: String { address }
}

/// A rough kind of failure for the reports, from the error's type and never its text.
func errorKind(_ error: Error) -> AnalyticsErrorKind {
    if let error = error as? MangaError {
        switch error {
        case .Challenge: return .blocked
        case .Offline: return .network
        case .Failed: return .other
        }
    }
    if let error = error as? URLError { return error.code == .timedOut ? .timeout : .network }
    if error is DecodingError { return .parse }
    if error is CocoaError { return .storage }
    return .other
}

/// What a screen needs to say about a failed call. `failed` names what did not work, in plain words; the message says why.
/// The error is reported as `error_shown` on the screen showing now, unless `report` is off (for a failure nobody sees yet).
func describe(_ error: Error, _ failed: String = Copy.Settings.couldNotLoadScreen, report: Bool = true) -> (title: String, message: String) {
    if report { Events.errorShown(place: Analytics.current, kind: errorKind(error)) }
    if let error = error as? MangaError {
        switch error {
        case .Challenge(let url, _): return (Copy.Settings.browserCheckTitle, Copy.Settings.browserCheckMessage(URL(string: url)?.host ?? url))
        case .Offline(let url, _): return (Copy.Settings.couldNotReachTitle, Copy.Settings.couldNotReachMessage(URL(string: url)?.host ?? url))
        case .Failed(let message): return (failed, message)
        }
    }
    return (failed, error.localizedDescription)
}

/// A series being opened: the source it comes from and its id.
struct SeriesRef: Hashable {
    let source: String
    let id: String
    let title: String
    let cover: String?
    /// The card this was opened from, so the screen can zoom out of it. It is not part of which series this is.
    var origin = ""

    static func == (a: SeriesRef, b: SeriesRef) -> Bool { a.source == b.source && a.id == b.id }
    func hash(into hasher: inout Hasher) { hasher.combine(source); hasher.combine(id) }
}

extension UpdateEntry {
    var key: String { "\(source)/\(id)" }
}
