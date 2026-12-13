import SwiftUI

/// What stands in for a feed or a list while it loads. It is the real row or card, drawn with made-up words and no picture,
/// so the words become grey bars and the picture a grey block. The real view sets every size, so nothing moves when the
/// data comes. It takes no taps, a screen reader says only "Loading", and it fades in and out (still when Reduce Motion is on).
private struct Skeleton: ViewModifier {
    @State private var dim = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .redacted(reason: .placeholder)
            .opacity(dim ? 0.5 : 1)
            .animation(.easeInOut(duration: 0.9).repeatForever(autoreverses: true), value: dim)
            .onAppear { dim = !reduceMotion }
            .allowsHitTesting(false)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Copy.Ui.loading)
    }
}

/// A list of cards (chapters, a catalogue, search answers) before its rows arrive.
struct AkiListSkeleton: View {
    var rows = 3

    var body: some View {
        VStack(spacing: 12) {
            ForEach(0..<rows, id: \.self) { _ in
                AkiListCard(thumbnail: nil, label: "Author name", title: "A title of a book", badges: ["12 Mar 2024"])
            }
        }
        .modifier(Skeleton())
    }
}

/// The home feed before its first answer: the leading picture and two shelves. `ranked` is a source's own feed, whose first shelf is the Top 10.
struct AkiFeedSkeleton: View {
    var ranked = false

    var body: some View {
        // The spacing of the column the feed sits in on Home.
        VStack(alignment: .leading, spacing: 18) {
            RoundedRectangle(cornerRadius: Aki.cardRadius, style: .continuous).fill(Aki.secondary).frame(height: AkiBillboard.height)
            shelf(title: "Top ten", ranked: ranked)
            shelf(title: "New releases", ranked: false)
        }
        .modifier(Skeleton())
    }

    private func shelf(title: String, ranked: Bool) -> some View {
        AkiShelf(title: title, subtitle: ranked ? "Source name" : nil) {
            ForEach(0..<4, id: \.self) { index in
                AkiPoster(title: "A title of a series", cover: nil, caption: "12 chapters", rank: ranked ? index + 1 : nil, width: ranked ? 116 : 128)
            }
        }
    }
}

/// The picks screen before its first answer: the leading card and a row of wide cards, with the sizes of the real ones.
struct AkiPicksSkeleton: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 22) {
            AkiShelf(title: "New and talked about", subtitle: "Started in the last 14 months") {
                AkiPickHero(title: "A title of a series", cover: nil, tag: "New", meta: "Manhwa · 78 / 100", from: "r/manhwa", summary: "A few lines about what the series is about, so that the card has the height of the real one.", counter: "1 / 12")
            }
            AkiShelf(title: "Being read right now", subtitle: "Ongoing titles that people discussed") {
                ForEach(0..<2, id: \.self) { _ in AkiPickWide(title: "A title of a series", cover: nil, meta: "Manhwa · 2025", from: "r/manhwa", threads: "2 threads") }
            }
        }
        .modifier(Skeleton())
    }
}
