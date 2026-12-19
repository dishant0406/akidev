import SwiftUI

// The one shape of the "people are talking about" screen: a place, a cover, a title and one quiet line.
// The covers carry the look. There is no card around a row, so the page stays calm.

/// One title of a list. It sits flat on the page with a hairline above it.
struct AkiPickRow: View {
    let rank: Int
    let title: String
    let cover: String?
    /// What it is (`Manhwa`) and how many threads (`12 threads`): one line, or two at the largest text sizes.
    let kind: String
    let threads: String
    var divider = true
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        // At the largest text sizes the place goes, so the words have the room.
        let large = textSize.isAccessibilitySize
        VStack(spacing: 0) {
            if divider { Rectangle().fill(Aki.secondary).frame(height: 1).padding(.leading, large ? 0 : 42) }
            HStack(spacing: 14) {
                if !large {
                    Text("\(rank)")
                        .font(.system(.title3, design: .rounded, weight: .bold))
                        .monospacedDigit()
                        .minimumScaleFactor(0.6)
                        .lineLimit(1)
                        .foregroundStyle(Aki.textMuted)
                        .frame(width: 28)
                }
                AkiImage(url: cover, placeholder: 1.5, fill: true)
                    .frame(width: 72)
                    .clipShape(RoundedRectangle(cornerRadius: Aki.thumbRadius, style: .continuous))
                VStack(alignment: .leading, spacing: 4) {
                    AkiText(title, .bodyStrong, lines: 3)
                    if large {
                        AkiText(kind, .caption, tone: .muted, lines: 1)
                        AkiText(threads, .caption, tone: .muted, lines: 1)
                    } else {
                        AkiText("\(kind) · \(threads)", .caption, tone: .muted, lines: 1)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.vertical, 12)
        }
        .contentShape(Rectangle())
    }
}
