import SwiftUI

// The four shapes of the "people are talking about" screen. Each list has its own, so the four do not look alike.

/// A bold line and one quiet line under it: the head of a section that is not a shelf.
struct AkiSectionHeader: View {
    let title: String
    var hint: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            AkiText(title, .heading, lines: 1).accessibilityAddTraits(.isHeader)
            if let hint { AkiText(hint, .caption, tone: .muted) }
        }
    }
}

/// A flat label over a picture. Not glass: glass is for controls.
private struct MediaChip: View {
    let text: String

    var body: some View {
        AkiText(text, .captionStrong, tone: .onMedia, lines: 1)
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(Aki.onMedia.opacity(0.2), in: Capsule())
    }
}

/// The score of a title, in a soft yellow pill.
private struct RatingPill: View {
    let text: String

    var body: some View {
        AkiText(text, .captionStrong, tone: .text, lines: 1, digits: true)
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(Aki.accentSoft, in: Capsule())
    }
}

/// A cover standing sharp on a blurred, darkened copy of itself, with the title, what it is and a few lines about it.
/// A title is as wide as the shelf, less a strip of the next one so it shows that it scrolls (the only one takes it all).
struct AkiPickHero: View {
    let title: String
    let cover: String?
    let tag: String
    let meta: String
    let from: String
    var summary: String?
    /// `3 / 12`, when there are more.
    var counter: String?
    var single = false
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        // With very large text the side-by-side layout leaves no room for words, so stack it.
        let layout = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 16)) : AnyLayout(HStackLayout(alignment: .top, spacing: 16))
        VStack(alignment: .leading, spacing: 14) {
            layout {
                AkiImage(url: cover, placeholder: 1.5, fill: true)
                    .frame(width: 132)
                    .clipShape(RoundedRectangle(cornerRadius: Aki.thumbRadius, style: .continuous))
                    .shadow(color: Aki.shadow, radius: 12, y: 6)
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        AkiBadge(tag, style: .primary)
                        Spacer(minLength: 0)
                        if let counter { AkiText(counter, .captionStrong, tone: .onMedia, lines: 1, digits: true).opacity(0.8) }
                    }
                    AkiText(title, .title, tone: .onMedia, lines: 3)
                    AkiText(meta, .caption, tone: .onMedia, lines: 1).opacity(0.8)
                    if !from.isEmpty {
                        HStack(alignment: .firstTextBaseline, spacing: 6) {
                            AkiIcon("chats", size: 13, tone: .onMedia)
                            AkiText(from, .caption, tone: .onMedia, lines: 2)
                        }
                        .opacity(0.7)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            // At the largest text sizes the lines would run on for screens in a narrow card; the title page has the full text.
            if let summary, !textSize.isAccessibilitySize { AkiText(summary, .caption, tone: .onMedia, lines: 3, reserves: true).opacity(0.85) }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background {
            AkiImage(url: cover, free: true)
                .blur(radius: 30)
                .scaleEffect(1.4)
                .overlay(LinearGradient(colors: [Aki.scrim, Aki.scrimBottom], startPoint: .top, endPoint: .bottom))
        }
        .clipShape(RoundedRectangle(cornerRadius: Aki.cardRadius, style: .continuous))
        .contentShape(RoundedRectangle(cornerRadius: Aki.cardRadius, style: .continuous))
        .containerRelativeFrame(.horizontal) { width, _ in single ? width : width - 28 }
    }
}

/// A card as wide as one and a third on a phone: the cover, the title, where it comes from and how many threads.
struct AkiPickWide: View {
    let title: String
    let cover: String?
    let meta: String
    let from: String
    let threads: String
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let layout = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12)) : AnyLayout(HStackLayout(spacing: 12))
        AkiCard(padding: 10) {
            layout {
                AkiImage(url: cover, placeholder: 1.5, fill: true)
                    .frame(width: 76)
                    .clipShape(RoundedRectangle(cornerRadius: Aki.thumbRadius, style: .continuous))
                VStack(alignment: .leading, spacing: 4) {
                    AkiText(title, .bodyStrong, lines: 2)
                    AkiText(meta, .caption, tone: .muted, lines: 1)
                    if !from.isEmpty { AkiText(from, .caption, tone: .muted, lines: 1) }
                    Spacer(minLength: 0)
                    HStack(spacing: 6) {
                        Circle().fill(Aki.primary).frame(width: 8, height: 8)
                        AkiText(threads, .captionStrong, lines: 1)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .frame(width: 290)
    }
}

/// The card that holds a ranked list. Its rows are `AkiPickRankRow`.
struct AkiPickRanking<Content: View>: View {
    @ViewBuilder var content: () -> Content

    var body: some View {
        AkiCard(padding: 12) { VStack(spacing: 0, content: content) }
    }
}

/// One place in a ranked list: the number, the cover, the title, a line about it and the score.
struct AkiPickRankRow: View {
    let rank: Int
    let title: String
    let cover: String?
    var hook: String?
    let detail: String
    var rating: String?
    var divider = true
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        // At the largest text sizes the line about the title and the score pill leave the words no room, so the line goes
        // (the title page has it) and the score moves under the title.
        let large = textSize.isAccessibilitySize
        VStack(spacing: 0) {
            if divider { Rectangle().fill(Aki.secondary).frame(height: 1).padding(.leading, 46) }
            HStack(spacing: 12) {
                Text("\(rank)")
                    .font(.system(.title, design: .rounded, weight: .heavy))
                    .monospacedDigit()
                    .minimumScaleFactor(0.6)
                    .lineLimit(1)
                    .foregroundStyle(Aki.text)
                    .frame(width: 34)
                AkiImage(url: cover, placeholder: 1.5, fill: true)
                    .frame(width: 56)
                    .clipShape(RoundedRectangle(cornerRadius: Aki.thumbRadius, style: .continuous))
                VStack(alignment: .leading, spacing: 3) {
                    AkiText(title, .bodyStrong, lines: 2)
                    if let hook, !large { AkiText(hook, .caption, tone: .muted, lines: 1) }
                    AkiText(detail, .caption, tone: .muted, lines: 1)
                    if let rating, large { RatingPill(text: rating) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if let rating, !large { RatingPill(text: rating) }
            }
            .padding(.vertical, 8)
        }
        .contentShape(Rectangle())
    }
}

/// A tall cover with its title on it and the score in the corner; what it is and how many threads, below.
struct AkiPickPoster: View {
    let title: String
    let cover: String?
    var rating: String?
    let caption: String
    @Environment(\.dynamicTypeSize) private var textSize
    private let width: CGFloat = 156

    var body: some View {
        let large = textSize.isAccessibilitySize
        VStack(alignment: .leading, spacing: 8) {
            ZStack(alignment: .bottomLeading) {
                AkiImage(url: cover, placeholder: 1.5, fill: true)
                if !large {
                    LinearGradient(colors: [.clear, Aki.scrimBottom], startPoint: .center, endPoint: .bottom)
                    AkiText(title, .bodyStrong, tone: .onMedia, lines: 2).padding(12)
                }
            }
            .frame(width: width)
            .overlay(alignment: .topTrailing) {
                if let rating {
                    AkiText(rating, .captionStrong, tone: .onPrimary, lines: 1, digits: true)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5)
                        .background(Aki.primary, in: Capsule())
                        .padding(10)
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: Aki.thumbRadius, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: Aki.thumbRadius, style: .continuous))
            if large { AkiText(title, .bodyStrong, lines: 2).frame(width: width, alignment: .leading) }
            AkiText(caption, .caption, tone: .muted, lines: 1).frame(width: width, alignment: .leading)
        }
    }
}
