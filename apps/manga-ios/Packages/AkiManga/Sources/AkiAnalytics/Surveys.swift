import Foundation
import PostHog

// PostHog decides when a survey is due and records the answers. The app draws it.
// These plain types carry a survey to the app without the app importing PostHog.

public enum SurveyKind {
    case open
    case link(address: String)
    case rating(emoji: Bool, range: ClosedRange<Int>, lowLabel: String, highLabel: String)
    case choice(choices: [String], multiple: Bool, openChoice: Bool)
}

public struct SurveyQuestion {
    public let text: String
    public let detail: String?
    public let optional: Bool
    public let buttonText: String?
    public let kind: SurveyKind
}

public enum SurveyAnswer {
    case text(String)
    case link(clicked: Bool)
    case rating(Int)
    case choices([String])
}

/// One survey on its way to the screen. Use it on the main thread.
public final class SurveyRun: Identifiable {
    public let id: String
    public let questions: [SurveyQuestion]
    public let firstQuestion: Int
    /// The survey's own thank-you line, if it has one.
    public let thanks: String?
    /// Set by the app: the screen closes when the SDK stops the survey (for example when reports are switched off).
    public var onStopped: (() -> Void)?

    private let survey: PostHogDisplaySurvey
    private let onShown: OnPostHogSurveyShown
    private let onResponse: OnPostHogSurveyResponse
    private let onClosed: OnPostHogSurveyClosed
    /// True once the survey is closed, by the person or by the SDK.
    public private(set) var isClosed = false

    init(_ survey: PostHogDisplaySurvey, onShown: @escaping OnPostHogSurveyShown, onResponse: @escaping OnPostHogSurveyResponse, onClosed: @escaping OnPostHogSurveyClosed) {
        self.survey = survey
        self.onShown = onShown
        self.onResponse = onResponse
        self.onClosed = onClosed
        id = survey.id
        firstQuestion = survey.initialQuestionIndex
        thanks = survey.appearance?.thankYouMessageHeader.flatMap { $0.isEmpty ? nil : $0 }
        questions = survey.questions.map(Self.question)
    }

    /// Tell PostHog the survey is on screen.
    public func shown() { onShown(survey) }

    /// Send the answer. Returns the next question, or nil when the survey is over (then it is closed too).
    public func answer(_ answer: SurveyAnswer, at index: Int) -> Int? {
        var multiple = false
        if case .choice(_, let many, _) = questions[index].kind { multiple = many }
        return send(Self.response(answer, multiple: multiple), at: index)
    }

    /// Send an empty answer for an optional question.
    public func skip(at index: Int) -> Int? {
        let empty: PostHogSurveyResponse
        switch questions[index].kind {
        case .open: empty = .openEnded(nil)
        case .link: empty = .link(false)
        case .rating: empty = .rating(nil)
        case .choice(_, let multiple, _): empty = multiple ? .multipleChoice(nil) : .singleChoice(nil)
        }
        return send(empty, at: index)
    }

    /// The person closed the survey. Safe to call more than once.
    public func close() {
        guard !isClosed else { return }
        isClosed = true
        onClosed(survey)
    }

    /// The SDK stopped the survey.
    func stopped() {
        close()
        onStopped?()
    }

    private func send(_ response: PostHogSurveyResponse, at index: Int) -> Int? {
        guard let next = onResponse(survey, index, response), !next.isSurveyCompleted, next.questionIndex < questions.count else {
            close()
            return nil
        }
        return next.questionIndex
    }

    private static func response(_ answer: SurveyAnswer, multiple: Bool) -> PostHogSurveyResponse {
        switch answer {
        case .text(let text): .openEnded(text)
        case .link(let clicked): .link(clicked)
        case .rating(let value): .rating(value)
        case .choices(let options): multiple ? .multipleChoice(options) : .singleChoice(options.first)
        }
    }

    private static func question(_ question: PostHogDisplaySurveyQuestion) -> SurveyQuestion {
        let kind: SurveyKind
        switch question {
        case let link as PostHogDisplayLinkQuestion: kind = .link(address: link.link ?? "")
        case let rating as PostHogDisplayRatingQuestion:
            kind = .rating(emoji: rating.ratingType == .emoji, range: rating.scaleLowerBound...max(rating.scaleLowerBound, rating.scaleUpperBound), lowLabel: rating.lowerBoundLabel, highLabel: rating.upperBoundLabel)
        case let choice as PostHogDisplayChoiceQuestion:
            kind = .choice(choices: choice.choices, multiple: choice.isMultipleChoice, openChoice: choice.hasOpenChoice)
        default: kind = .open
        }
        return SurveyQuestion(text: question.question, detail: question.questionDescription, optional: question.isOptional, buttonText: question.buttonText, kind: kind)
    }
}

/// The SDK calls this when a survey is due. It hands the survey to the app (or keeps it until the app is ready).
final class SurveyDelegate: NSObject, PostHogSurveysDelegate {
    private var current: SurveyRun?

    func renderSurvey(_ survey: PostHogDisplaySurvey, onSurveyShown: @escaping OnPostHogSurveyShown, onSurveyResponse: @escaping OnPostHogSurveyResponse, onSurveyClosed: @escaping OnPostHogSurveyClosed) {
        let run = SurveyRun(survey, onShown: onSurveyShown, onResponse: onSurveyResponse, onClosed: { [weak self] survey in
            self?.current = nil
            onSurveyClosed(survey)
        })
        current = run
        Analytics.deliver(run)
    }

    func cleanupSurveys() {
        current?.stopped()
        current = nil
    }
}
