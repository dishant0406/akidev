import SwiftUI

/// A round glass button with one symbol: back, save, refresh.
struct AkiIconButton: View {
    let symbol: String
    let label: String
    var tint: Color?
    /// Over a picture the symbol is white.
    var onMedia = false
    /// How dark the glass is over a picture: the reader turns it up, since a white page would otherwise make the glass pale.
    var scrim = Aki.scrim
    var size: CGFloat = 44
    let action: () -> Void
    var body: some View {
        // The count of presses is kept outside the button (see `AkiPlays`), because the button is often rebuilt the moment it is pressed.
        Button { AkiPlays.shared.press(label); action() } label: {
            AkiIcon(symbol, size: size * 0.5, tone: tint != nil ? .onPrimary : (onMedia ? .onMedia : .text), play: AkiPlays.shared.count(label), playOnAppear: AkiPlays.shared.isRecent(label))
                .frame(width: size, height: size)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
        .akiGlass(.circle, tint: tint ?? (onMedia ? scrim : nil))
        // A small button still has a 44 pt hit area; the glass keeps its size.
        .frame(minWidth: 44, minHeight: 44)
        .contentShape(Rectangle())
    }

    /// The round face alone, for a menu that supplies its own button.
    var face: some View {
        AkiIcon(symbol, size: size * 0.5, tone: tint != nil ? .onPrimary : (onMedia ? .onMedia : .text))
            .frame(width: size, height: size)
            .contentShape(Circle())
    }
}
