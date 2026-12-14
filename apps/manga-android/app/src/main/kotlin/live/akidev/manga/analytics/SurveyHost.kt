package live.akidev.manga.analytics

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.posthog.surveys.OnPostHogSurveyClosed
import com.posthog.surveys.OnPostHogSurveyResponse
import com.posthog.surveys.OnPostHogSurveyShown
import com.posthog.surveys.PostHogDisplaySurvey
import com.posthog.surveys.PostHogNextSurveyQuestion
import com.posthog.surveys.PostHogSurveyResponse
import com.posthog.surveys.PostHogSurveysDelegate

/** A survey PostHog wants on the screen, with the three calls PostHog needs back. PostHog records nothing unless they are made. */
class ActiveSurvey(
    val survey: PostHogDisplaySurvey,
    private val onShown: OnPostHogSurveyShown,
    private val onResponse: OnPostHogSurveyResponse,
    private val onClosed: OnPostHogSurveyClosed,
) {
    private var closed = false

    /** The survey is on the screen. */
    fun shown() = onShown(survey)

    /** One question answered. The answer says which question comes next, or that the survey is done. */
    fun answer(index: Int, response: PostHogSurveyResponse): PostHogNextSurveyQuestion? = onResponse(survey, index, response)

    /** The survey is over (finished, skipped or swiped away). Tells PostHog once, then the app stops showing it. */
    fun close() {
        if (closed) return
        closed = true
        onClosed(survey)
        SurveyHost.finished(this)
    }
}

/** Receives surveys from the SDK and holds the one to show. This file does not draw anything: the app shows [active] in its own sheet. */
object SurveyHost : PostHogSurveysDelegate {
    var active by mutableStateOf<ActiveSurvey?>(null)
        private set

    override fun renderSurvey(survey: PostHogDisplaySurvey, onSurveyShown: OnPostHogSurveyShown, onSurveyResponse: OnPostHogSurveyResponse, onSurveyClosed: OnPostHogSurveyClosed) {
        active = ActiveSurvey(survey, onSurveyShown, onSurveyResponse, onSurveyClosed)
    }

    /** The SDK stops surveys (reports switched off): the sheet goes away without telling PostHog anything. */
    override fun cleanupSurveys() {
        active = null
    }

    fun finished(survey: ActiveSurvey) {
        if (active === survey) active = null
    }
}
