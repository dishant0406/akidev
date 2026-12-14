import AkiAnalytics
import SwiftUI

/// A survey from PostHog, drawn with our own parts: one question at a time. The words of the survey come from PostHog.
struct SurveySheet: View {
    let run: SurveyRun
    @Environment(\.dismiss) private var dismiss
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var index: Int
    @State private var finished = false
    @State private var shownSent = false
    @State private var detent = PresentationDetent.medium

    init(run: SurveyRun) {
        self.run = run
        _index = State(initialValue: min(run.firstQuestion, max(run.questions.count - 1, 0)))
    }

    private var slide: AnyTransition {
        reduceMotion ? .opacity : .asymmetric(insertion: .offset(x: 24).combined(with: .opacity), removal: .offset(x: -24).combined(with: .opacity))
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            ZStack {
                if finished {
                    thanks.transition(.opacity)
                } else if run.questions.indices.contains(index) {
                    // A new step each time, so the last answer does not stay in the next question.
                    SurveyStep(question: run.questions[index], isLast: index == run.questions.count - 1, send: send, skip: skip).id(index).transition(slide)
                }
            }
        }
        .presentationDetents([.medium, .large], selection: $detent)
        .analyticsScreen(.surveySheet)
        .onAppear {
            run.onStopped = { dismiss() }
            guard !shownSent else { return }
            shownSent = true
            run.shown()
            fit()
        }
        .onChange(of: index) { fit() }
        // A swipe down closes it as well. Closing twice does nothing.
        .onDisappear { run.close() }
    }

    private var header: some View {
        let total = max(run.questions.count, 1)
        return HStack(spacing: 14) {
            AkiProgressBar(fraction: finished ? 1 : Double(index + 1) / Double(total))
                .akiAnimation(value: index)
                .akiAnimation(value: finished)
                .accessibilityLabel(Copy.Survey.progressDescription(index + 1, total))
            AkiText(Copy.Survey.progress(finished ? total : index + 1, total), .captionStrong, tone: .muted, digits: true)
            AkiIconButton(symbol: "close", label: Copy.Survey.close, size: 40) { dismiss() }
        }
        .padding(.horizontal, 24)
        .padding(.top, 20)
        .padding(.bottom, 4)
    }

    private var thanks: some View {
        VStack(spacing: 18) {
            Spacer(minLength: 0)
            AkiIcon("check", size: 34, tone: .onPrimary, duotone: false)
                .frame(width: 84, height: 84)
                .background(Aki.primary, in: Circle())
            AkiText(run.thanks ?? Copy.Survey.thankYou, .title, align: .center)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 24)
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
        .onTapGesture { dismiss() }
        .safeAreaInset(edge: .bottom) {
            AkiButton(Copy.Survey.done, variant: .primary, size: .large, fullWidth: true) { dismiss() }
                .padding(.horizontal, 24).padding(.vertical, 12).background(Aki.background)
        }
        // It closes itself after a moment.
        .task {
            try? await Task.sleep(for: .seconds(2.5))
            dismiss()
        }
    }

    /// A typed answer or a list of choices needs room: the sheet goes full height for it and comes back for the rest.
    private func fit() {
        guard run.questions.indices.contains(index) else { return }
        switch run.questions[index].kind {
        case .open, .choice: detent = .large
        default: detent = .medium
        }
    }

    private func send(_ answer: SurveyAnswer) { move(run.answer(answer, at: index)) }
    private func skip() { move(run.skip(at: index)) }

    private func move(_ next: Int?) {
        withAnimation(AkiMotion.settle(reduceMotion)) {
            if let next { index = next } else { finished = true }
        }
    }
}

private struct SurveyStep: View {
    let question: SurveyQuestion
    let isLast: Bool
    let send: (SurveyAnswer) -> Void
    let skip: () -> Void
    @Environment(\.openURL) private var openURL
    @State private var text = ""
    @State private var rating: Int?
    @State private var picked: [String] = []

    private var isLink: Bool { if case .link = question.kind { true } else { false } }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                VStack(alignment: .leading, spacing: 8) {
                    AkiText(question.text, .title)
                    if let detail = question.detail, !detail.isEmpty { AkiText(plain(detail), .body, tone: .muted) }
                    if case .choice(_, true, _) = question.kind { AkiText(Copy.Survey.pickMany, .caption, tone: .muted) }
                }
                input
            }
            .padding(.horizontal, 24)
            .padding(.top, 16)
            .padding(.bottom, 12)
        }
        .scrollDismissesKeyboard(.interactively)
        // The buttons stay in view however long the text is, and rise above the keyboard.
        .safeAreaInset(edge: .bottom) {
            VStack(spacing: 4) {
                AkiButton(buttonTitle, variant: .primary, size: .large, fullWidth: true, action: submit).disabled(!ready).opacity(ready ? 1 : 0.45)
                if question.optional || isLink { AkiButton(Copy.Survey.skip, variant: .ghost, fullWidth: true, action: skip) }
            }
            .padding(.horizontal, 24).padding(.top, 12).padding(.bottom, 8)
            .background(Aki.background)
        }
    }

    @ViewBuilder private var input: some View {
        switch question.kind {
        case .open:
            AkiTextArea(text: $text, height: 160, prose: true, label: question.text, placeholder: Copy.Survey.answerPlaceholder)
        case .link:
            EmptyView()
        case .rating(let emoji, let range, let low, let high):
            if emoji { faces(range) } else { chips(range, low: low, high: high) }
        case .choice(let choices, let multiple, _):
            VStack(spacing: 10) {
                ForEach(choices, id: \.self) { choice in
                    let on = picked.contains(choice)
                    AkiTap { toggle(choice, multiple: multiple) } label: {
                        HStack(spacing: 12) {
                            AkiText(choice, .bodyStrong, tone: on ? .onPrimary : .text)
                            Spacer(minLength: 8)
                            if multiple { AkiIcon(on ? "check-solid" : "check", size: 20, tone: on ? .onPrimary : .muted, duotone: false) }
                        }
                        .padding(.horizontal, 20).padding(.vertical, 16)
                        .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
                        .background(on ? Aki.primary : Aki.surface, in: RoundedRectangle(cornerRadius: Aki.thumbRadius + 6, style: .continuous))
                    }
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .akiAnimation(quick: true, value: picked)
        }
    }

    /// Faces (or thumbs) in a row, big to hit. The chosen one grows and its word shows below.
    private func faces(_ range: ClosedRange<Int>) -> some View {
        VStack(spacing: 14) {
            HStack(spacing: 8) {
                ForEach(Array(range), id: \.self) { value in
                    let on = rating == value
                    AkiTap { rating = on ? nil : value } label: {
                        AkiText(face(value, range), .display, align: .center)
                            .frame(maxWidth: .infinity, minHeight: 60)
                            .background(on ? Aki.primary : Aki.surface, in: Circle())
                            .scaleEffect(on ? 1.12 : 1)
                    }
                    .accessibilityLabel(Copy.Survey.ratingLabel(value))
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .akiAnimation(quick: true, value: rating)
            AkiText(faceWord, .bodyStrong, tone: .muted, align: .center).frame(maxWidth: .infinity, minHeight: 24)
        }
    }

    /// Numbers in round chips, wrapping to a second row, with the two end words under them.
    private func chips(_ range: ClosedRange<Int>, low: String, high: String) -> some View {
        VStack(spacing: 10) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 48), spacing: 8)], spacing: 8) {
                ForEach(Array(range), id: \.self) { value in
                    let on = rating == value
                    AkiTap { rating = on ? nil : value } label: {
                        AkiText("\(value)", .bodyStrong, tone: on ? .onPrimary : .text, align: .center, digits: true)
                            .frame(maxWidth: .infinity, minHeight: 48)
                            .background(on ? Aki.primary : Aki.surface, in: Circle())
                    }
                    .accessibilityLabel(Copy.Survey.ratingLabel(value))
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .akiAnimation(quick: true, value: rating)
            if !low.isEmpty || !high.isEmpty {
                HStack(alignment: .top) {
                    AkiText(low, .caption, tone: .muted)
                    Spacer(minLength: 12)
                    AkiText(high, .caption, tone: .muted, align: .trailing)
                }
            }
        }
    }

    private var buttonTitle: String {
        if let own = question.buttonText, !own.isEmpty { return own }
        if isLink { return Copy.Survey.openLink }
        return isLast ? Copy.Survey.submit : Copy.Survey.next
    }

    /// Can the person send now? An optional question can always be sent as it is (or skipped).
    private var ready: Bool {
        if question.optional { return true }
        switch question.kind {
        case .open: return !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        case .link: return true
        case .rating: return rating != nil
        case .choice: return !picked.isEmpty
        }
    }

    private func submit() {
        switch question.kind {
        case .open: send(.text(text.trimmingCharacters(in: .whitespacesAndNewlines)))
        case .link(let address):
            if let url = URL(string: address), !address.isEmpty { openURL(url) }
            send(.link(clicked: true))
        case .rating: if let rating { send(.rating(rating)) } else { skip() }
        case .choice: picked.isEmpty ? skip() : send(.choices(picked))
        }
    }

    private func toggle(_ choice: String, multiple: Bool) {
        if !multiple { picked = picked == [choice] ? [] : [choice] } else if let at = picked.firstIndex(of: choice) { picked.remove(at: at) } else { picked.append(choice) }
    }

    /// The faces of an emoji scale, from unhappy to happy. Two points are a thumb up and down.
    private func face(_ value: Int, _ range: ClosedRange<Int>) -> String {
        let faces = range.count == 2 ? ["👍", "👎"] : range.count == 3 ? ["😞", "😐", "🙂"] : ["😡", "😞", "😐", "🙂", "😍"]
        return faces.indices.contains(value - range.lowerBound) ? faces[value - range.lowerBound] : "\(value)"
    }

    /// The word under the chosen face (five faces only).
    private var faceWord: String {
        guard case .rating(_, let range, _, _) = question.kind, range.count == 5, let rating else { return "" }
        switch rating - range.lowerBound {
        case 0: return Copy.Survey.emoji1
        case 1: return Copy.Survey.emoji2
        case 2: return Copy.Survey.emoji3
        case 3: return Copy.Survey.emoji4
        default: return Copy.Survey.emoji5
        }
    }

    /// Survey descriptions can hold HTML. Show the words only.
    private func plain(_ html: String) -> String {
        html.replacingOccurrences(of: "<[^>]+>", with: "", options: .regularExpression)
    }
}
