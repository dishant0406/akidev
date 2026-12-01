import SwiftUI

enum AkiButtonVariant {
    /// The main action: yellow glass.
    case primary
    case glass
    case ghost
    case destructive
}

enum AkiButtonSize {
    case small, regular, large

    var height: CGFloat {
        switch self {
        case .small: 44
        case .regular: 48
        case .large: 56
        }
    }
}

struct AkiButton: View {
    let title: String
    var icon: String?
    var variant: AkiButtonVariant = .glass
    var size: AkiButtonSize = .regular
    var fullWidth = false
    let action: () -> Void

    init(_ title: String, icon: String? = nil, variant: AkiButtonVariant = .glass, size: AkiButtonSize = .regular, fullWidth: Bool = false, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.variant = variant
        self.size = size
        self.fullWidth = fullWidth
        self.action = action
    }

    var body: some View {
        Button { AkiPlays.shared.press(title); action() } label: {
            HStack(spacing: 8) {
                if let icon { AkiIcon(icon, size: 15, tone: tone, play: AkiPlays.shared.count(title), playOnAppear: AkiPlays.shared.isRecent(title)) }
                AkiText(title, .bodyStrong, tone: tone, align: .center)
            }
            .padding(.horizontal, 20)
            .frame(maxWidth: fullWidth ? .infinity : nil)
            // A minimum, so a long title or a large text size wraps instead of being cut off.
            .frame(minHeight: size.height)
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .akiGlassIf(variant != .ghost, tint: variant == .primary ? Aki.primary : nil)
    }

    private var tone: AkiTone {
        switch variant {
        case .primary: .onPrimary
        case .destructive: .destructive
        case .glass, .ghost: .text
        }
    }
}
