import Foundation

/// A small label on an item's title line.
enum WhatsNewTag: String, Equatable {
    case new, improved, fixed
}

/// The icon names a payload may use. Anything else shows `sparkle`.
let whatsNewIcons = ["bolt", "book", "bell", "sparkle", "search", "download", "heart", "globe", "shield", "gear", "play", "star"]

/// One line of the sheet: an icon, a short title, a few words under it and maybe a tag.
struct WhatsNewItem: Equatable {
    let title: String
    let body: String
    var icon = "sparkle"
    var tag: WhatsNewTag?
}

struct WhatsNewContent: Equatable {
    let title: String
    let items: [WhatsNewItem]
}

/// What the sheet should do now. `version` is the latest store version, for the reports (and for `new`, what to remember).
enum WhatsNewDecision: Equatable {
    case nothing
    case new(WhatsNewContent, version: String)
    case missing(WhatsNewContent, version: String)
}

/// Decides what to show from the flag's JSON (PostHog sends it as an object, or as text holding one).
/// - `appVersion`: this build, such as "1.11".
/// - `lastSeen`: the version whose "new" sheet was shown last.
/// - `lastMissingDay`: the day (`yyyy-MM-dd`, phone time) the "missing" sheet was shown last.
/// - `today`: today in the same form.
/// It only decides. The caller remembers what it showed.
func decideWhatsNew(payload: Any?, appVersion: String, lastSeen: String?, lastMissingDay: String?, today: String) -> WhatsNewDecision {
    guard let json = parseObject(payload),
          let latest = json["version"] as? String,
          let order = compareVersions(appVersion, latest)
    else { return .nothing }

    switch order {
    case .orderedSame:
        guard lastSeen != latest, let content = parseContent(json["new"]) else { return .nothing }
        return .new(content, version: latest)
    case .orderedAscending:
        guard lastMissingDay != today, let content = parseContent(json["missing"]) else { return .nothing }
        return .missing(content, version: latest)
    case .orderedDescending:
        return .nothing  // A beta build, ahead of the store.
    }
}

/// A new install is on the latest version already, so it gets no "new" sheet on top of the welcome screens:
/// at the first start this version is marked as seen. Nil means leave it alone.
func versionToMarkSeen(lastSeen: String?, isNewInstall: Bool, appVersion: String) -> String? {
    lastSeen == nil && isNewInstall ? appVersion : nil
}

/// Compares "1.9" and "1.12" part by part as numbers. Nil when either is not numbers and dots.
func compareVersions(_ a: String, _ b: String) -> ComparisonResult? {
    let left = a.split(separator: ".", omittingEmptySubsequences: false).map { Int($0) }
    let right = b.split(separator: ".", omittingEmptySubsequences: false).map { Int($0) }
    guard !left.contains(nil), !right.contains(nil) else { return nil }
    let x = left.compactMap { $0 }, y = right.compactMap { $0 }
    for i in 0..<max(x.count, y.count) {
        let p = i < x.count ? x[i] : 0, q = i < y.count ? y[i] : 0
        if p != q { return p < q ? .orderedAscending : .orderedDescending }
    }
    return .orderedSame
}

/// Today as `yyyy-MM-dd` on the phone's calendar.
func dayString(_ date: Date = .now) -> String {
    let parts = Calendar.current.dateComponents([.year, .month, .day], from: date)
    return String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0)
}

private let maxItems = 8, maxTitle = 80, maxBody = 400

private func parseObject(_ payload: Any?) -> [String: Any]? {
    if let object = payload as? [String: Any] { return object }
    guard let text = payload as? String, let data = text.data(using: .utf8) else { return nil }
    return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
}

/// Nil when there is nothing to show (no items). Long text is cut, and extra items are dropped.
private func parseContent(_ value: Any?) -> WhatsNewContent? {
    guard let object = value as? [String: Any] else { return nil }
    let items = (object["items"] as? [Any] ?? []).compactMap { raw -> WhatsNewItem? in
        guard let item = raw as? [String: Any] else { return nil }
        let title = String((item["title"] as? String ?? "").prefix(maxTitle))
        let body = String((item["body"] as? String ?? "").prefix(maxBody))
        guard !title.isEmpty || !body.isEmpty else { return nil }
        let icon = (item["icon"] as? String)?.lowercased() ?? ""
        let tag = (item["tag"] as? String).flatMap { WhatsNewTag(rawValue: $0.lowercased()) }
        return WhatsNewItem(title: title, body: body, icon: whatsNewIcons.contains(icon) ? icon : "sparkle", tag: tag)
    }
    guard !items.isEmpty else { return nil }
    return WhatsNewContent(title: String((object["title"] as? String ?? "").prefix(maxTitle)), items: Array(items.prefix(maxItems)))
}
