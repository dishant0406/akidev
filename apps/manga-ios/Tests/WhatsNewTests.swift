import XCTest

final class WhatsNewTests: XCTestCase {
    private func payload(_ version: String?, new: Bool = true, missing: Bool = true) -> [String: Any] {
        let section: (String) -> [String: Any] = { ["title": $0, "items": [["title": "A", "body": "b"]]] }
        var json: [String: Any] = [:]
        if let version { json["version"] = version }
        if new { json["new"] = section("New") }
        if missing { json["missing"] = section("Missing") }
        return json
    }

    private func decide(_ payload: Any?, app: String = "1.12", seen: String? = nil, day: String? = nil, today: String = "2026-12-14") -> WhatsNewDecision {
        decideWhatsNew(payload: payload, appVersion: app, lastSeen: seen, lastMissingDay: day, today: today)
    }

    private func isNew(_ d: WhatsNewDecision) -> Bool { if case .new = d { true } else { false } }
    private func isMissing(_ d: WhatsNewDecision) -> Bool { if case .missing = d { true } else { false } }

    func testEqualVersionShowsNew() {
        guard case .new(let content, let version) = decide(payload("1.12")) else { return XCTFail("expected new") }
        XCTAssertEqual(version, "1.12")
        XCTAssertEqual(content.title, "New")
        XCTAssertEqual(content.items, [WhatsNewItem(title: "A", body: "b")])
    }

    func testNewIsShownOncePerVersion() {
        XCTAssertEqual(decide(payload("1.12"), seen: "1.12"), .nothing)
        XCTAssertTrue(isNew(decide(payload("1.12"), seen: "1.11")))
        // Seen on a day long ago: the day does not matter for "new".
        XCTAssertEqual(decide(payload("1.12"), seen: "1.12", day: "2020-01-01"), .nothing)
    }

    func testLowerVersionShowsMissing() {
        guard case .missing(let content, let version) = decide(payload("1.13")) else { return XCTFail("expected missing") }
        XCTAssertEqual(version, "1.13")
        XCTAssertEqual(content.title, "Missing")
    }

    func testMissingIsShownOncePerDay() {
        XCTAssertEqual(decide(payload("1.13"), day: "2026-12-14"), .nothing)
        XCTAssertTrue(isMissing(decide(payload("1.13"), day: "2026-12-13")))
        XCTAssertTrue(isMissing(decide(payload("1.13"), day: nil)))
    }

    func testHigherVersionShowsNothing() {
        XCTAssertEqual(decide(payload("1.11"), app: "1.12"), .nothing)
    }

    func testVersionsCompareAsNumbers() {
        // As text "1.9" is after "1.12". As numbers it is before.
        XCTAssertTrue(isMissing(decide(payload("1.12"), app: "1.9")))
        XCTAssertEqual(decide(payload("1.9"), app: "1.12"), .nothing)
        XCTAssertEqual(compareVersions("1.9", "1.12"), .orderedAscending)
        XCTAssertEqual(compareVersions("2.0", "1.12"), .orderedDescending)
        XCTAssertEqual(compareVersions("1.12", "1.12.0"), .orderedSame)
        XCTAssertEqual(compareVersions("1.12.1", "1.12"), .orderedDescending)
    }

    func testMissingSectionOptional() {
        XCTAssertEqual(decide(payload("1.13", missing: false)), .nothing)
        XCTAssertEqual(decide(payload("1.12", new: false)), .nothing)
    }

    func testNoPayloadOrNoVersionShowsNothing() {
        XCTAssertEqual(decide(nil), .nothing)
        XCTAssertEqual(decide(payload(nil)), .nothing)
        XCTAssertEqual(decide([String: Any]()), .nothing)
        XCTAssertEqual(decide(["version": 1.12, "new": [:]]), .nothing)
    }

    func testBadJsonShowsNothing() {
        XCTAssertEqual(decide("{ not json"), .nothing)
        XCTAssertEqual(decide("[1, 2, 3]"), .nothing)
        XCTAssertEqual(decide(42), .nothing)
        XCTAssertEqual(decide(payload("one.two")), .nothing)
        XCTAssertEqual(decide(payload("")), .nothing)
        XCTAssertEqual(decide(payload("1.12"), app: "beta"), .nothing)
        XCTAssertEqual(decide(["version": "1.12", "new": "text"]), .nothing)
        XCTAssertEqual(decide(["version": "1.12", "new": ["title": "T", "items": "x"]]), .nothing)
        XCTAssertEqual(decide(["version": "1.12", "new": ["title": "T", "items": [1, "x", [String: Any]()]]]), .nothing)
    }

    func testPayloadAsJsonText() {
        let text = #"{"version":"1.12","new":{"title":"Hi","items":[{"title":"A","body":"b"}]}}"#
        XCTAssertTrue(isNew(decide(text)))
    }

    func testLongTextAndManyItemsAreCapped() {
        let items = (0..<20).map { _ in ["title": String(repeating: "t", count: 500), "body": String(repeating: "b", count: 5000)] }
        let json: [String: Any] = ["version": "1.12", "new": ["title": String(repeating: "x", count: 500), "items": items]]
        guard case .new(let content, _) = decide(json) else { return XCTFail("expected new") }
        XCTAssertEqual(content.items.count, 8)
        XCTAssertEqual(content.title.count, 80)
        XCTAssertEqual(content.items[0].title.count, 80)
        XCTAssertEqual(content.items[0].body.count, 400)
    }

    func testNewInstallMarksCurrentVersionSeen() {
        let mark = versionToMarkSeen(lastSeen: nil, isNewInstall: true, appVersion: "1.12")
        XCTAssertEqual(mark, "1.12")
        // With that mark, the latest version shows no "new" sheet.
        XCTAssertEqual(decide(payload("1.12"), app: "1.12", seen: mark), .nothing)
        // An old install, or one that already has a mark, is left alone.
        XCTAssertNil(versionToMarkSeen(lastSeen: nil, isNewInstall: false, appVersion: "1.12"))
        XCTAssertNil(versionToMarkSeen(lastSeen: "1.11", isNewInstall: true, appVersion: "1.12"))
    }

    private func items(_ list: [[String: Any]]) -> [WhatsNewItem] {
        guard case .new(let content, _) = decide(["version": "1.12", "new": ["title": "T", "items": list]]) else { return [] }
        return content.items
    }

    func testIconAndTagAreRead() {
        let found = items([["title": "A", "icon": "bolt", "tag": "improved"], ["title": "B", "icon": "Heart", "tag": "FIXED"]])
        XCTAssertEqual(found, [WhatsNewItem(title: "A", body: "", icon: "bolt", tag: .improved), WhatsNewItem(title: "B", body: "", icon: "heart", tag: .fixed)])
    }

    func testBadIconAndTagFallBack() {
        let found = items([["title": "A", "icon": "rocket", "tag": "hot"], ["title": "B", "icon": 7, "tag": 3], ["title": "C"]])
        XCTAssertEqual(found.map(\.icon), ["sparkle", "sparkle", "sparkle"])
        XCTAssertEqual(found.map(\.tag), [nil, nil, nil])
    }

    func testEveryListedIconIsAccepted() {
        let found = items(whatsNewIcons.map { ["title": $0, "icon": $0] })
        XCTAssertEqual(found.map(\.icon), Array(whatsNewIcons.prefix(8)))
    }

    func testDayStringUsesLocalCalendar() {
        var parts = DateComponents(); parts.year = 2026; parts.month = 3; parts.day = 5; parts.hour = 23; parts.minute = 59
        XCTAssertEqual(dayString(Calendar.current.date(from: parts)!), "2026-03-05")
    }
}
