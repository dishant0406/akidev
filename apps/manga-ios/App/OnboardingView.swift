import AkiAnalytics
import SwiftUI

/// The first screen of a fresh install: what does the person read? Both stay in the app; the answer only decides what comes first.
struct OnboardingView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var chosen: ReaderKind?
    @State private var shown = false

    var body: some View {
        ZStack {
            AkiAurora()
            VStack(spacing: 28) {
                Spacer(minLength: 20)
                VStack(spacing: 18) {
                    AkiLogo(size: 76)
                        .padding(10)
                        .akiGlass(.rounded(34), interactive: false)
                        .shadow(color: Aki.shadow, radius: 18, y: 8)
                    VStack(spacing: 10) {
                        AkiText(Copy.Home.whatDoYouRead, .display, align: .center)
                        AkiText(Copy.Home.onboardingIntro, .body, tone: .muted, align: .center)
                    }
                }
                .reveal(shown, delay: 0, reduceMotion: reduceMotion)
                AkiGlassGroup(spacing: 14) {
                    HStack(alignment: .top, spacing: 14) {
                        card(.manga, detail: Copy.Home.mangaChoice) { AkiMangaArt() }
                            .reveal(shown, delay: 0.12, reduceMotion: reduceMotion)
                        card(.books, detail: Copy.Home.booksChoice) { AkiBooksArt() }
                            .reveal(shown, delay: 0.22, reduceMotion: reduceMotion)
                    }
                }
                AkiText(Copy.Home.changeLaterHint, .caption, tone: .muted, align: .center)
                    .reveal(shown, delay: 0.32, reduceMotion: reduceMotion)
                Spacer(minLength: 20)
            }
            .padding(.horizontal, 20)
            .frame(maxWidth: 560)
        }
        .analyticsScreen(.onboardingKind)
        .onAppear { shown = true }
        .akiHaptic(.success, trigger: chosen)
    }

    private func card<Art: View>(_ kind: ReaderKind, detail: String, @ViewBuilder art: @escaping () -> Art) -> some View {
        AkiChoiceCard(title: kind.title, detail: detail, state: chosen == nil ? .rest : chosen == kind ? .chosen : .passed, action: { choose(kind) }, art: art)
            .disabled(chosen != nil)
    }

    /// The card takes the yellow and the other steps back, and then the app opens on what was chosen.
    private func choose(_ kind: ReaderKind) {
        withAnimation(AkiMotion.settle(reduceMotion)) { chosen = kind }
        Task {
            try? await Task.sleep(for: .milliseconds(450))
            model.prefs.readerKind = kind
            Events.readerKindChosen(kind: AnalyticsReaderKind(rawValue: kind.rawValue) ?? .manga, firstTime: true)
            model.tab = model.tabs.first ?? .home
        }
    }
}

private extension View {
    /// Comes up from below and fades in, a moment after the one before. With Reduce Motion it only fades.
    func reveal(_ shown: Bool, delay: Double, reduceMotion: Bool) -> some View {
        opacity(shown ? 1 : 0)
            .offset(y: shown || reduceMotion ? 0 : 24)
            .animation(.spring(duration: 0.7, bounce: 0.12).delay(delay), value: shown)
    }
}
