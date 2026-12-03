import SwiftUI

/// A tap that pushes a screen for a value.
struct AkiLink<Value: Hashable, Label: View>: View {
    let value: Value
    @ViewBuilder var label: () -> Label

    var body: some View {
        NavigationLink(value: value, label: label).buttonStyle(AkiPressStyle())
    }
}

/// A tap that opens a series, zooming out of the card that was tapped. `place` tells apart the same series shown twice on one screen.
struct AkiSeriesLink<Label: View>: View {
    let source: String
    let id: String
    let title: String
    let cover: String?
    let place: String
    let space: Namespace.ID
    @ViewBuilder var label: () -> Label

    init(source: String, id: String, title: String, cover: String?, place: String, in space: Namespace.ID, @ViewBuilder label: @escaping () -> Label) {
        (self.source, self.id, self.title, self.cover, self.place, self.space, self.label) = (source, id, title, cover, place, space, label)
    }

    var body: some View {
        let tag = "\(place)-\(id)"
        AkiLink(value: SeriesRef(source: source, id: id, title: title, cover: cover, origin: tag), label: label)
            .matchedTransitionSource(id: tag, in: space)
    }
}

/// A tap that does something: wraps any content (a card, a cover) as a button without the default look.
struct AkiTap<Label: View>: View {
    let action: () -> Void
    @ViewBuilder var label: () -> Label

    var body: some View {
        Button(action: action, label: label).buttonStyle(AkiPressStyle())
    }
}

extension View {
    /// The screen a pushed value opens.
    func akiDestination<Value: Hashable, Destination: View>(for type: Value.Type, @ViewBuilder _ destination: @escaping (Value) -> Destination) -> some View {
        navigationDestination(for: type, destination: destination)
    }

    /// The zoom into a series from the card it was opened from; a series opened from anywhere else slides in as usual.
    @ViewBuilder func akiZoom(from origin: String, in space: Namespace.ID) -> some View {
        if origin.isEmpty { self } else { navigationTransition(.zoom(sourceID: origin, in: space)) }
    }

    /// The tab bar floats above content: scrolling content leaves room for it.
    func underTabBar() -> some View {
        contentMargins(.bottom, 104, for: .scrollContent)
            .scrollEdgeEffectStyle(.soft, for: .top)
            .scrollEdgeEffectStyle(.soft, for: .bottom)
    }

    /// A screen's content: the side margins and top room every screen has, and on a wide screen (an iPad) a column in the middle instead of
    /// lines running the whole width. Lists of cards take a narrower column than a grid of covers.
    func akiPage(narrow: Bool = false) -> some View {
        padding(.horizontal, 20).padding(.top, 8)
            .frame(maxWidth: narrow ? 640 : 720)
            .frame(maxWidth: .infinity)
    }

    /// The floating bars of a reader (back and settings at the top, the controls at the bottom): the width of a phone, in the middle,
    /// so on an iPad they are not pushed to its far corners.
    func akiBar() -> some View {
        frame(maxWidth: 640).frame(maxWidth: .infinity)
    }

    /// A custom header replaces the navigation bar.
    func akiNoNavigationBar() -> some View { toolbar(.hidden, for: .navigationBar) }
}

/// With a custom header the navigation bar is hidden; this keeps the swipe-from-the-edge back gesture.
extension UINavigationController: @retroactive UIGestureRecognizerDelegate {
    override open func viewDidLoad() {
        super.viewDidLoad()
        interactivePopGestureRecognizer?.delegate = self
    }

    public func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
        viewControllers.count > 1
    }
}
