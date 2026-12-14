// swift-tools-version: 6.1
import PackageDescription

// The Rust engine (see crates/manga and crates/manga-ffi) and its generated Swift bindings.
// Run apps/manga-ios/scripts/build-ffi.sh to produce Akimanga.xcframework and akimanga.swift.
let package = Package(
    name: "AkiManga",
    platforms: [.iOS("26.0")],
    products: [
        .library(name: "AkiManga", targets: ["AkiManga"]),
        .library(name: "AkiAnalytics", targets: ["AkiAnalytics"]),
    ],
    dependencies: [
        // Only the surveys part: no session replay (libwebp) and no crash reporter (PLCrashReporter), which saves 557 KB.
        .package(url: "https://github.com/PostHog/posthog-ios.git", from: "4.0.0", traits: ["Surveys"]),
    ],
    targets: [
        .target(
            name: "AkiAnalytics",
            dependencies: [.product(name: "PostHog", package: "posthog-ios")],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .binaryTarget(name: "akimangaFFI", path: "Akimanga.xcframework"),
        .target(
            name: "AkiManga",
            dependencies: ["akimangaFFI"],
            // The generated bindings are Swift 5 code.
            swiftSettings: [.swiftLanguageMode(.v5)],
            // The engine's database is the iPhone's own SQLite, not a copy inside the engine.
            linkerSettings: [.linkedLibrary("sqlite3")]
        ),
    ]
)
