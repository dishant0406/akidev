import SwiftUI

/// An icon from our own set (design/icons): `name` is the outline, `name-solid` the filled one. It is drawn from the shared `icons.json`,
/// the same file the Android app reads.
/// The size follows Dynamic Type, up to 1.4x so bars and buttons keep their shape.
///
/// Every icon has its own move (design/icons/motion.mjs): a door opens, a lid lifts, a knob slides. It plays once, never in a loop,
/// each time `play` goes up.
struct AkiIcon: View {
    let name: String
    var size: CGFloat = 18
    var tone: AkiTone = .text
    /// The soft tint inside the shapes. `nil` decides alone: tinted only for a muted or normal colour at 18 pt or more, flat (line only)
    /// on yellow, over a picture and at small sizes, where the tint turns muddy. Pass `true` or `false` to force it.
    var duotone: Bool?
    /// Raise this counter to play the move once.
    var play = 0
    /// Also plays when the icon first appears (the tab bar makes a new icon for the tab you pick).
    var playOnAppear = false
    @ScaledMetric private var scale: CGFloat = 1
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// 0 at rest. A play runs it to 1 and puts it back to 0 (every move looks the same at both ends).
    @State private var progress: CGFloat = 0
    @State private var playing = false

    init(_ name: String, size: CGFloat = 18, tone: AkiTone = .text, duotone: Bool? = nil, play: Int = 0, playOnAppear: Bool = false) {
        self.name = name
        self.size = size
        self.tone = tone
        self.duotone = duotone
        self.play = play
        self.playOnAppear = playOnAppear
    }

    private var tinted: Bool {
        duotone ?? (size >= 18 && tone != .onPrimary && tone != .onMedia)
    }

    var body: some View {
        let side = size * min(scale, 1.4)
        AkiIconDrawing(parts: AkiIcons.all[name] ?? [], tinted: tinted, progress: progress)
            .frame(width: side, height: side)
            .foregroundStyle(tone.color)
            .onChange(of: play) { old, new in if new > old { run() } }
            .onAppear { if playOnAppear && play > 0 { run() } }
            // A picture of a symbol: a button or row names the action, so VoiceOver must not read the icon name.
            .accessibilityHidden(true)
    }

    private func run() {
        guard !reduceMotion, !playing else { return }
        let seconds = 0.7
        playing = true
        Task {
            withAnimation(.linear(duration: seconds)) { progress = 1 }
            try? await Task.sleep(for: .seconds(seconds))
            var reset = Transaction()
            reset.disablesAnimations = true
            withTransaction(reset) { progress = 0; playing = false }
        }
    }
}

/// Draws the parts of one icon at `progress` of their move. `progress` is animatable, so SwiftUI draws every step of a play.
private struct AkiIconDrawing: View, @preconcurrency Animatable {
    let parts: [AkiIconPart]
    let tinted: Bool
    var progress: CGFloat

    var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    var body: some View {
        Canvas { context, size in
            let line = StrokeStyle(lineWidth: AkiIcons.width, lineCap: .round, lineJoin: .round)
            // The tints go first, under every line.
            for pass in 0...1 {
                for part in parts where pass == 1 || (tinted && part.tint) {
                    var c = context
                    c.scaleBy(x: size.width / 24, y: size.height / 24)
                    c.concatenate(part.transform(progress))
                    let fill = FillStyle(eoFill: part.kind == .fill)
                    if pass == 0 {
                        c.opacity = AkiIcons.tint
                        c.fill(part.path, with: .foreground, style: fill)
                        continue
                    }
                    switch part.kind {
                    case .stroke: c.stroke(part.path, with: .foreground, style: line)
                    case .solid: c.fill(part.path, with: .foreground); c.stroke(part.path, with: .foreground, style: line)
                    case .dot, .fill: c.fill(part.path, with: .foreground, style: fill)
                    }
                }
            }
        }
    }
}

/// One part of an icon and its move. Numbers are in the 24-unit icon grid.
struct AkiIconPart {
    enum Kind: String, Decodable { case stroke, dot, solid, fill }

    let kind: Kind
    let tint: Bool
    let path: Path
    let pivot: CGPoint
    let rotate: CGFloat
    let sx: CGFloat
    let sy: CGFloat
    /// A scale that grows and shrinks back, on top of the shape.
    let bs: CGFloat
    let x: CGFloat
    let y: CGFloat
    let shape: AkiMoveShape
    let delay: CGFloat
    let span: CGFloat

    /// Where the part is at `progress` of the move.
    func transform(_ progress: CGFloat) -> CGAffineTransform {
        let local = min(max((progress - delay) / span, 0), 1)
        let w = shape.value(local)
        let breath = bs * sin(.pi * local)
        var t = CGAffineTransform(translationX: x * w, y: y * w)
        t = t.translatedBy(x: pivot.x, y: pivot.y)
        t = t.rotated(by: rotate * w * .pi / 180)
        t = t.scaledBy(x: 1 + sx * w + breath, y: 1 + sy * w + breath)
        return t.translatedBy(x: -pivot.x, y: -pivot.y)
    }
}

enum AkiMoveShape: String, Decodable {
    /// Out and back.
    case bump
    /// Swings both ways and settles.
    case wave
    /// Eases through a turn, which looks like rest at the end.
    case turn

    func value(_ p: CGFloat) -> CGFloat {
        switch self {
        case .bump: sin(.pi * p)
        case .wave: sin(2 * .pi * p) * (1 - p)
        case .turn: p * p * (3 - 2 * p)
        }
    }
}

/// Every icon, read once from `icons.json` (design/icons/data, packed into the app as a resource).
enum AkiIcons {
    private struct File: Decodable {
        let tint: Double
        let width: Double
        let icons: [String: [Raw]]
    }

    private struct Raw: Decodable {
        let k: AkiIconPart.Kind
        let tint: Bool
        let d: String
        let pivot: [CGFloat]
        let rotate, sx, sy, bs, x, y, delay, span: CGFloat
        let shape: AkiMoveShape
    }

    private static let file: File? = {
        guard let url = Bundle.main.url(forResource: "icons", withExtension: "json"), let data = try? Data(contentsOf: url) else { return nil }
        return try? JSONDecoder().decode(File.self, from: data)
    }()

    static let tint = CGFloat(file?.tint ?? 0.22)
    static let width = CGFloat(file?.width ?? 2)

    static let all: [String: [AkiIconPart]] = (file?.icons ?? [:]).mapValues { list in
        list.map {
            AkiIconPart(kind: $0.k, tint: $0.tint, path: path($0.d), pivot: CGPoint(x: $0.pivot[0], y: $0.pivot[1]), rotate: $0.rotate, sx: $0.sx, sy: $0.sy,
                        bs: $0.bs, x: $0.x, y: $0.y, shape: $0.shape, delay: $0.delay, span: $0.span)
        }
    }

    /// Reads a path of M, L, C and Z in absolute numbers (that is all build.mjs writes).
    private static func path(_ d: String) -> Path {
        var spaced = ""
        for character in d { spaced += character.isLetter ? " \(character) " : String(character) }
        let tokens = spaced.split(separator: " ")
        var path = Path()
        var i = 0
        func number() -> CGFloat { defer { i += 1 }; return CGFloat(Double(tokens[i]) ?? 0) }
        func point() -> CGPoint { CGPoint(x: number(), y: number()) }
        while i < tokens.count {
            let command = tokens[i]
            i += 1
            switch command {
            case "M": path.move(to: point())
            case "L": path.addLine(to: point())
            case "C":
                let first = point(), second = point(), end = point()
                path.addCurve(to: end, control1: first, control2: second)
            default: path.closeSubpath()
            }
        }
        return path
    }
}

/// Counts the presses of buttons that have an icon, by name, outside the buttons themselves. A button is often rebuilt the moment it is
/// pressed (the screen it sits on changes), and a counter kept inside it would start again from 0 and lose the move.
@Observable @MainActor
final class AkiPlays {
    static let shared = AkiPlays()
    private(set) var counts: [String: Int] = [:]
    private var last: [String: Date] = [:]

    func press(_ key: String) {
        counts[key, default: 0] += 1
        last[key] = .now
    }

    func count(_ key: String) -> Int { counts[key] ?? 0 }

    /// True just after a press: a button rebuilt right now should carry on with the move.
    func isRecent(_ key: String) -> Bool { Date.now.timeIntervalSince(last[key] ?? .distantPast) < 0.5 }
}
