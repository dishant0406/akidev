import AkiAnalytics
import Foundation
import Observation
import SwiftUI

enum Appearance: String, CaseIterable {
    case system, light, dark
    var title: String {
        switch self {
        case .system: Copy.Settings.AppearanceName.system
        case .light: Copy.Settings.AppearanceName.light
        case .dark: Copy.Settings.AppearanceName.dark
        }
    }
    var scheme: ColorScheme? { self == .light ? .light : self == .dark ? .dark : nil }
}

/// What the person mostly reads. Everything is always there; this only decides what comes first.
enum ReaderKind: String, CaseIterable {
    case manga, books
    var title: String { self == .manga ? Copy.Settings.mangaAndComics : Copy.Home.books }
}

enum ReaderBackground: String, CaseIterable {
    case pitch = "black", slate = "grey"
    var title: String { self == .pitch ? Copy.Settings.ReaderBackgroundName.black : Copy.Settings.ReaderBackgroundName.darkGrey }
    var color: Color { self == .pitch ? Aki.stage : Aki.stageAlt }
}

enum OrientationLock: String, CaseIterable {
    case auto, portrait, landscape
    var title: String {
        switch self {
        case .auto: Copy.Settings.OrientationName.auto
        case .portrait: Copy.Settings.OrientationName.portrait
        case .landscape: Copy.Settings.OrientationName.landscape
        }
    }
    var mask: UIInterfaceOrientationMask { self == .portrait ? .portrait : self == .landscape ? .landscape : .allButUpsideDown }
}

enum LibrarySort: String, CaseIterable {
    case recent = "Last read", added = "Date added", title = "Title", unread = "Unread"
    case chapters = "Total chapters", latest = "Latest chapter", random = "Random"

    var label: String {
        switch self {
        case .recent: Copy.Books.SortName.recent
        case .added: Copy.Books.SortName.added
        case .title: Copy.Books.SortName.title
        case .unread: Copy.Home.unread
        case .chapters: Copy.Settings.sortTotalChapters
        case .latest: Copy.Settings.sortLatestChapter
        case .random: Copy.Settings.sortRandom
        }
    }
}

/// What the person chose in Settings, kept in UserDefaults so it survives launches.
@MainActor @Observable
final class Preferences {
    private let defaults = UserDefaults.standard

    /// Nil until the person has said (a fresh install asks).
    var readerKind: ReaderKind? {
        didSet {
            defaults.set(readerKind?.rawValue, forKey: "readerKind")
            // The first choice is reported by the onboarding screen; this is a later change in Settings.
            if let readerKind, oldValue != nil, readerKind != oldValue {
                Events.readerKindChosen(kind: AnalyticsReaderKind(rawValue: readerKind.rawValue) ?? .manga, firstTime: false)
                changed(.readerKind, readerKind.rawValue)
            }
        }
    }
    var appearance: Appearance { didSet { defaults.set(appearance.rawValue, forKey: "appearance"); changed(.appearance, appearance.rawValue) } }
    /// Languages to keep (empty is all).
    var languages: [String] { didSet { defaults.set(languages, forKey: "languages"); changed(.languagesSet, bucket: languages.count) } }
    var defaultMode: ReadingMode { didSet { defaults.set(defaultMode.rawValue, forKey: "defaultMode"); changed(.defaultMode, defaultMode.rawValue) } }
    /// Swap which screen edge goes forward.
    var invertTaps: Bool { didSet { defaults.set(invertTaps, forKey: "invertTaps"); readerChanged(.invertTaps) } }
    var readerBackground: ReaderBackground { didSet { defaults.set(readerBackground.rawValue, forKey: "readerBackground"); readerChanged(.background) } }
    var orientation: OrientationLock { didSet { defaults.set(orientation.rawValue, forKey: "orientation"); readerChanged(.orientation) } }
    /// How fast the reader's strip scrolls when set going.
    var autoScrollSpeed: AutoScrollSpeed { didSet { defaults.set(autoScrollSpeed.rawValue, forKey: "autoScrollSpeed"); readerChanged(.autoScrollSpeed) } }
    /// How the library is ordered, and whether that order is turned round.
    var librarySort: LibrarySort { didSet { defaults.set(librarySort.rawValue, forKey: "librarySort"); changed(.librarySort, "\(librarySort)") } }
    var libraryReversed: Bool { didSet { defaults.set(libraryReversed, forKey: "libraryReversed"); changed(.libraryReversed, libraryReversed) } }
    /// What saving a series does about categories: nothing (0), ask which (-1), or put it on that category (its id).
    var saveCategory: Int64 { didSet { defaults.set(saveCategory, forKey: "saveCategory"); changed(.saveCategory, saveCategory == 0 ? "none" : saveCategory == -1 ? "ask" : "category") } }
    /// How books look: the type, the margins and the theme.
    var bookStyle: BookStyle { didSet { defaults.set(try? JSONEncoder().encode(bookStyle), forKey: "bookStyle") } }
    var keepAwake: Bool { didSet { defaults.set(keepAwake, forKey: "keepAwake"); readerChanged(.keepAwake) } }
    /// Anonymous usage and crash reports: on until the person turns them off.
    var shareReports: Bool {
        didSet {
            defaults.set(shareReports, forKey: "shareReports")
            Analytics.setEnabled(shareReports)
            // Turning them off cannot be reported: the switch stops it first.
            if shareReports && !oldValue { Events.reportsTurnedOn() }
        }
    }
    /// The version whose "What's New" was last shown, and the day (`yyyy-MM-dd`) the "you are missing out" note was last shown. Kept here only.
    var whatsNewSeen: String? { didSet { defaults.set(whatsNewSeen, forKey: "whatsNewSeen") } }
    var whatsNewMissingDay: String? { didSet { defaults.set(whatsNewMissingDay, forKey: "whatsNewMissingDay") } }
    /// A notification when a saved series gets new chapters (the person is asked for permission when turning it on).
    var notifyUpdates: Bool {
        didSet {
            defaults.set(notifyUpdates, forKey: "notifyUpdates")
            changed(.notifyUpdates, notifyUpdates)
            Events.updateAlertsSwitched(on: notifyUpdates)
        }
    }
    /// Keep new chapters of saved series on the device without being asked.
    var autoDownload: Bool { didSet { defaults.set(autoDownload, forKey: "autoDownload"); changed(.autoDownload, autoDownload) } }
    /// Auto downloads wait for Wi-Fi: on unless the person says otherwise.
    var downloadOnWifiOnly: Bool { didSet { defaults.set(downloadOnWifiOnly, forKey: "downloadOnWifiOnly"); changed(.wifiOnly, downloadOnWifiOnly) } }
    /// How the shelf of books is ordered.
    var bookSort: BookSort { didSet { defaults.set(bookSort.rawValue, forKey: "bookSort"); changed(.bookSort, "\(bookSort)") } }
    var bookReversed: Bool { didSet { defaults.set(bookReversed, forKey: "bookReversed"); changed(.bookReversed, bookReversed) } }
    /// The voice model that reads books aloud (its id); empty until one is chosen.
    var voiceModel: String { didSet { defaults.set(voiceModel, forKey: "voiceModel") } }
    /// The voice of that model that reads (its id); empty is the model's own.
    var voiceName: String { didSet { defaults.set(voiceName, forKey: "voiceName") } }
    /// How fast a book is read aloud, as a multiple of the voice's own pace.
    var speechRate: Double { didSet { defaults.set(speechRate, forKey: "speechRate"); changed(.speechRate, String(format: "%g", speechRate)) } }

    /// Reports a change in Settings: a fixed id and an enum or on/off value, never text. The reader's own settings
    /// (`reader_setting_changed`) say only which one.
    private func changed(_ setting: AnalyticsSettingId, _ value: Any) { Events.settingChanged(setting: setting, value: "\(value)") }
    private func changed(_ setting: AnalyticsSettingId, bucket count: Int) { Events.settingChanged(setting: setting, value: Analytics.countBucket(count)) }
    private func readerChanged(_ setting: AnalyticsReaderSetting) { Events.readerSettingChanged(setting: setting) }

    /// How books look before the person has changed anything: a tablet's page is bigger and read from further, so its text starts larger.
    private static var firstBookStyle: BookStyle {
        var style = BookStyle()
        if UIDevice.current.userInterfaceIdiom == .pad { style.size = 24 }
        return style
    }

    init() {
        let defaults = UserDefaults.standard
        readerKind = defaults.string(forKey: "readerKind").flatMap(ReaderKind.init(rawValue:))
        appearance = Appearance(rawValue: defaults.string(forKey: "appearance") ?? "") ?? .system
        languages = defaults.stringArray(forKey: "languages") ?? []
        defaultMode = ReadingMode(rawValue: defaults.string(forKey: "defaultMode") ?? "") ?? .strip
        invertTaps = defaults.bool(forKey: "invertTaps")
        readerBackground = ReaderBackground(rawValue: defaults.string(forKey: "readerBackground") ?? "") ?? .pitch
        orientation = OrientationLock(rawValue: defaults.string(forKey: "orientation") ?? "") ?? .auto
        bookStyle = defaults.data(forKey: "bookStyle").flatMap { try? JSONDecoder().decode(BookStyle.self, from: $0) } ?? Self.firstBookStyle
        keepAwake = defaults.bool(forKey: "keepAwake")
        shareReports = defaults.object(forKey: "shareReports") as? Bool ?? true
        whatsNewSeen = defaults.string(forKey: "whatsNewSeen")
        whatsNewMissingDay = defaults.string(forKey: "whatsNewMissingDay")
        saveCategory = Int64(defaults.integer(forKey: "saveCategory"))
        librarySort = LibrarySort(rawValue: defaults.string(forKey: "librarySort") ?? "") ?? .recent
        libraryReversed = defaults.bool(forKey: "libraryReversed")
        autoScrollSpeed = AutoScrollSpeed(rawValue: defaults.string(forKey: "autoScrollSpeed") ?? "") ?? .normal
        notifyUpdates = defaults.bool(forKey: "notifyUpdates")
        autoDownload = defaults.bool(forKey: "autoDownload")
        downloadOnWifiOnly = defaults.object(forKey: "downloadOnWifiOnly") as? Bool ?? true
        bookSort = BookSort(rawValue: defaults.string(forKey: "bookSort") ?? "") ?? .recent
        bookReversed = defaults.bool(forKey: "bookReversed")
        voiceModel = defaults.string(forKey: "voiceModel") ?? ""
        voiceName = defaults.string(forKey: "voiceName") ?? ""
        speechRate = defaults.object(forKey: "speechRate") as? Double ?? 1
    }
}
