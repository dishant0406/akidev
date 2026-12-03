import SwiftUI

struct AkiMenuItem: Identifiable {
    let id = UUID()
    let title: String
    let icon: String
    var destructive = false
    var isSelected = false
    let action: () -> Void
}

/// A menu row only takes a picture, so the icon is drawn once into one (line only; marked as a template so the menu tints it like its text, in light and dark).
@MainActor private func menuImage(_ name: String) -> Image {
    let renderer = ImageRenderer(content: AkiIcon(name, size: 18, duotone: false))
    renderer.scale = 3
    return renderer.uiImage.map { Image(uiImage: $0.withRenderingMode(.alwaysTemplate)) } ?? Image(systemName: "circle")
}

/// One row of a menu: its icon (a tick when it is the chosen one) and its title.
private struct AkiMenuButton: View {
    let item: AkiMenuItem

    var body: some View {
        Button(role: item.destructive ? .destructive : nil, action: item.action) {
            Label { Text(item.title) } icon: { menuImage(item.isSelected ? "tick" : item.icon) }
        }
        .accessibilityAddTraits(item.isSelected ? .isSelected : [])
    }
}

/// A glass round button that opens a menu.
struct AkiMenu: View {
    let symbol: String
    let label: String
    var onMedia = false
    let items: [AkiMenuItem]

    var body: some View {
        Menu {
            ForEach(items) { item in
                AkiMenuButton(item: item)
            }
        } label: {
            AkiIconButton(symbol: symbol, label: label, onMedia: onMedia) {}.face
        }
        .akiGlass(.circle, tint: onMedia ? Aki.scrim : nil)
        .accessibilityLabel(label)
    }
}

extension View {
    /// Items that appear on a long press.
    func akiContextMenu(_ items: [AkiMenuItem]) -> some View {
        contextMenu {
            ForEach(items) { item in
                AkiMenuButton(item: item)
            }
        }
    }
}
