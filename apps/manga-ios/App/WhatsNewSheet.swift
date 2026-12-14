import AkiAnalytics
import SwiftUI

/// A What's New sheet that is showing: the news for people on the latest version, or the "a newer version is out" note for older ones.
struct WhatsNewPresented: Identifiable {
    let id = UUID()
    let kind: AnalyticsWhatsNewKind
    let version: String
    let content: WhatsNewContent
}

struct WhatsNewSheet: View {
    let shown: WhatsNewPresented
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var appeared = false

    private var missing: Bool { shown.kind == .missing }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                VStack(alignment: .leading, spacing: 12) {
                    AkiIcon(missing ? "up" : "sparkles", size: 22, tone: .onPrimary, duotone: false)
                        .frame(width: 48, height: 48)
                        .background(Aki.primary, in: Circle())
                    VStack(alignment: .leading, spacing: 6) {
                        AkiText(missing ? Copy.WhatsNew.missingTitle : shown.content.title, .title)
                        AkiText(Copy.WhatsNew.version(shown.version), .caption, tone: .muted)
                    }
                }
                VStack(alignment: .leading, spacing: 20) {
                    ForEach(Array(shown.content.items.enumerated()), id: \.offset) { index, item in
                        row(item).fadeUp(appeared, delay: 0.04 * Double(index), reduceMotion: reduceMotion)
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 32)
            .padding(.bottom, 16)
        }
        .overlay(alignment: .topTrailing) {
            AkiIconButton(symbol: "close", label: Copy.WhatsNew.close, size: 40) { dismiss() }.padding(.top, 20).padding(.trailing, 16)
        }
        // The buttons stay in view however long the list is.
        .safeAreaInset(edge: .bottom) {
            VStack(spacing: 4) {
                if missing {
                    AkiButton(Copy.WhatsNew.update, variant: .primary, size: .large, fullWidth: true) {
                        Events.whatsNewUpdateTapped()
                        if let store = URL(string: Copy.Notices.storeLink) { openURL(store) }
                        dismiss()
                    }
                    AkiButton(Copy.WhatsNew.notNow, variant: .ghost, fullWidth: true) { dismiss() }
                } else {
                    AkiButton(Copy.WhatsNew.gotIt, variant: .primary, size: .large, fullWidth: true) { dismiss() }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 12)
            .padding(.bottom, 8)
            .background(Aki.background)
        }
        .analyticsScreen(.whatsNewSheet)
        .onAppear {
            Events.whatsNewShown(kind: shown.kind, version: shown.version)
            appeared = true
        }
        // A swipe down and the buttons both end here, and both count as seen.
        .onDisappear { Events.whatsNewClosed(kind: shown.kind) }
    }

    private func row(_ item: WhatsNewItem) -> some View {
        HStack(alignment: .top, spacing: 16) {
            AkiIcon(Self.icon(item.icon), size: 22)
                .frame(width: 48, height: 48)
                .background(Aki.accent, in: Circle())
            VStack(alignment: .leading, spacing: 4) {
                // With very large text the tag goes on its own line, so it never breaks in two.
                let line = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 6)) : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 8))
                line {
                    AkiText(item.title, .heading)
                    if let tag = tag(item) {
                        AkiText(tag, .captionStrong, tone: .onPrimary)
                            .fixedSize()
                            .padding(.horizontal, 8).padding(.vertical, 2)
                            .background(Aki.primary, in: Capsule())
                    }
                }
                if !item.body.isEmpty { AkiText(item.body, .body, tone: .muted) }
            }
        }
        .accessibilityElement(children: .combine)
    }

    /// The small label. The note for an old version says what the update holds, whatever the payload tags.
    private func tag(_ item: WhatsNewItem) -> String? {
        if missing { return Copy.WhatsNew.tagInUpdate }
        switch item.tag {
        case .new: return Copy.WhatsNew.tagNew
        case .improved: return Copy.WhatsNew.tagImproved
        case .fixed: return Copy.WhatsNew.tagFixed
        case nil: return nil
        }
    }

    /// The payload's icon names, as the app's own icons.
    private static func icon(_ name: String) -> String {
        switch name {
        case "sparkle": "sparkles"
        case "gear": "settings"
        default: name
        }
    }
}

extension View {
    /// Fades up into place once `shown` turns on, after `delay` seconds. Reduce Motion: no movement and no wait.
    func fadeUp(_ shown: Bool, delay: Double, reduceMotion: Bool) -> some View {
        opacity(shown || reduceMotion ? 1 : 0)
            .offset(y: shown || reduceMotion ? 0 : 12)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.2).delay(delay), value: shown)
    }
}
