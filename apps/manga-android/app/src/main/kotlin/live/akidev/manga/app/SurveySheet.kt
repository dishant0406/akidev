package live.akidev.manga.app

import android.content.Intent
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.ExperimentalAnimationApi
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusEvent
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.net.toUri
import androidx.core.text.HtmlCompat
import com.posthog.surveys.PostHogDisplayChoiceQuestion
import com.posthog.surveys.PostHogDisplayLinkQuestion
import com.posthog.surveys.PostHogDisplayRatingQuestion
import com.posthog.surveys.PostHogDisplaySurveyQuestion
import com.posthog.surveys.PostHogDisplaySurveyRatingType
import com.posthog.surveys.PostHogDisplaySurveyTextContentType
import com.posthog.surveys.PostHogSurveyResponse
import kotlinx.coroutines.delay
import live.akidev.manga.analytics.ActiveSurvey
import live.akidev.manga.analytics.AnalyticsScreen
import live.akidev.manga.analytics.TrackScreen
import live.akidev.manga.design.*

/** The words PostHog sends can be HTML: show them as plain text. */
private fun plain(text: String?, type: PostHogDisplaySurveyTextContentType?) =
    if (type == PostHogDisplaySurveyTextContentType.HTML) HtmlCompat.fromHtml(text.orEmpty(), HtmlCompat.FROM_HTML_MODE_COMPACT).toString().trim() else text.orEmpty()

/** What to send when a question is skipped: PostHog records it as no answer. */
private fun empty(question: PostHogDisplaySurveyQuestion): PostHogSurveyResponse = when (question) {
    is PostHogDisplayRatingQuestion -> PostHogSurveyResponse.Rating(null)
    is PostHogDisplayChoiceQuestion -> if (question.isMultipleChoice) PostHogSurveyResponse.MultipleChoice(emptyList()) else PostHogSurveyResponse.SingleChoice("")
    is PostHogDisplayLinkQuestion -> PostHogSurveyResponse.Link(false)
    else -> PostHogSurveyResponse.Text("")
}

/** The "thank you" step is shown with this number, so it slides in like a question. */
private const val THANKS = -1

/**
 * A survey from PostHog, drawn in our own sheet: a progress bar, one question at a time, and buttons that never scroll away.
 * PostHog decides when a survey is due and keeps the answers; this sheet makes the three calls it needs: shown, an answer for each
 * question, and closed.
 */
@OptIn(ExperimentalAnimationApi::class)
@Composable
fun SurveySheet(active: ActiveSurvey) {
    val survey = active.survey
    val appearance = survey.appearance
    val total = survey.questions.size
    var index by remember { mutableIntStateOf(survey.initialQuestionIndex.coerceIn(0, (total - 1).coerceAtLeast(0))) }
    var thanks by remember { mutableStateOf(false) }
    TrackScreen(AnalyticsScreen.SurveySheet)
    LaunchedEffect(active) { active.shown() }
    if (total == 0) {
        LaunchedEffect(active) { active.close() }
        return
    }
    // The thank-you closes itself after a moment.
    LaunchedEffect(thanks) {
        if (thanks) {
            delay(2500)
            active.close()
        }
    }

    val question = survey.questions[index]
    var response by remember(index) { mutableStateOf<PostHogSurveyResponse?>(null) }
    val still = akiReduceMotion()
    val context = LocalContext.current
    val shift = with(androidx.compose.ui.platform.LocalDensity.current) { 24.dp.roundToPx() }

    fun send(answer: PostHogSurveyResponse) {
        val next = active.answer(index, answer)
        when {
            next == null && index + 1 < total -> index += 1
            next == null || next.isSurveyCompleted -> if (appearance?.displayThankYouMessage == true) thanks = true else active.close()
            else -> index = next.questionIndex.coerceIn(0, total - 1)
        }
    }
    fun submit() {
        val answer = response ?: empty(question)
        // A link question is answered by opening the link. Only web addresses are opened.
        if (question is PostHogDisplayLinkQuestion && answer is PostHogSurveyResponse.Link && answer.clicked) {
            val address = question.link?.takeIf { it.startsWith("https://") || it.startsWith("http://") }
            if (address != null) runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, address.toUri()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
        }
        send(answer)
    }

    // A text answer opens the keyboard: the sheet takes the whole height so the field and the buttons both stay in view.
    val typing = !thanks && question !is PostHogDisplayRatingQuestion && question !is PostHogDisplayChoiceQuestion && question !is PostHogDisplayLinkQuestion
    AkiSheet(active::close, full = typing) {
        Column(Modifier.fillMaxWidth().weight(1f, fill = typing)) {
            Header(if (thanks) total else index + 1, total, active::close)
            AnimatedContent(
                targetState = if (thanks) THANKS else index,
                modifier = Modifier.weight(1f, fill = typing),
                transitionSpec = {
                    // Sideways 24 dp with a fade; only a fade with Reduce motion.
                    if (still) fadeIn(tween(160)) togetherWith fadeOut(tween(120))
                    else (slideInHorizontally(tween(240)) { shift } + fadeIn(tween(240))) togetherWith (slideOutHorizontally(tween(160)) { -shift } + fadeOut(tween(160))) using SizeTransform(clip = false)
                },
                label = "question",
            ) { step ->
                Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    if (step == THANKS) Thanks(plain(appearance?.thankYouMessageHeader, null).ifEmpty { Copy.Survey.thankYou }, plain(appearance?.thankYouMessageDescription, appearance?.thankYouMessageDescriptionContentType))
                    else Answers(survey.questions[step], response.takeIf { step == index }) { response = it }
                }
            }
            // Outside the scrolling part, and above the keyboard: the buttons are always in view.
            Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                if (thanks) {
                    AkiButton(appearance?.thankYouMessageCloseButtonText?.takeIf { it.isNotBlank() } ?: Copy.Survey.done, variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, fullWidth = true, onClick = active::close)
                } else {
                    val answered = when (val now = response) {
                        is PostHogSurveyResponse.Text -> !now.text.isNullOrBlank()
                        is PostHogSurveyResponse.MultipleChoice -> !now.selectedChoices.isNullOrEmpty()
                        null -> false
                        else -> true
                    }
                    val last = index == total - 1
                    if (question is PostHogDisplayLinkQuestion) {
                        AkiButton(question.buttonText?.takeIf { it.isNotBlank() } ?: Copy.Survey.openLink, variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, fullWidth = true) {
                            response = PostHogSurveyResponse.Link(true)
                            submit()
                        }
                    } else {
                        val title = question.buttonText?.takeIf { it.isNotBlank() } ?: appearance?.submitButtonText?.takeIf { it.isNotBlank() && last } ?: if (last) Copy.Survey.submit else Copy.Survey.next
                        AkiButton(title, variant = AkiButtonVariant.Primary, size = AkiButtonSize.Large, fullWidth = true, enabled = answered || question.isOptional, onClick = ::submit)
                    }
                    if (question.isOptional) {
                        AkiButton(appearance?.skipButtonText?.takeIf { it.isNotBlank() } ?: Copy.Survey.skip, variant = AkiButtonVariant.Ghost, size = AkiButtonSize.Small, fullWidth = true) {
                            response = null
                            send(empty(question))
                        }
                    }
                }
            }
        }
    }
}

/** A thin bar that fills as the questions go by, a quiet "1/3", and the cross. */
@Composable
private fun Header(done: Int, total: Int, onClose: () -> Unit) {
    val fraction by animateFloatAsState(done.toFloat() / total, tween(300), label = "progress")
    Row(Modifier.fillMaxWidth().padding(start = 24.dp, end = 16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(
            Modifier.weight(1f).heightIn(min = 6.dp).clip(CircleShape).background(Aki.colors.secondary)
                .semantics { contentDescription = Copy.Survey.progressDescription(done.coerceAtMost(total), total) },
        ) {
            Box(Modifier.fillMaxWidth(fraction).heightIn(min = 6.dp).background(Aki.colors.primary, CircleShape))
        }
        if (total > 1) AkiText("${Copy.Survey.progress(done.coerceAtMost(total), total)}", AkiTextStyle.Caption, tone = AkiTone.Muted, tabular = true)
        AkiIconButton("close", Copy.Survey.close, onClick = onClose)
    }
}

@Composable
private fun Thanks(title: String, detail: String) {
    Column(Modifier.fillMaxWidth().padding(vertical = 24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        AkiIconTile("check", size = 72.dp, badge = true)
        AkiText(title, AkiTextStyle.Title, Modifier.padding(top = 8.dp), align = TextAlign.Center, isHeading = true)
        if (detail.isNotEmpty()) AkiText(detail, AkiTextStyle.Body, tone = AkiTone.Muted, align = TextAlign.Center)
    }
}

/** One question: its words, then the answers for its kind. */
@Composable
private fun Answers(question: PostHogDisplaySurveyQuestion, response: PostHogSurveyResponse?, onChange: (PostHogSurveyResponse?) -> Unit) {
    AkiText(question.question.orEmpty(), AkiTextStyle.Title, isHeading = true)
    val detail = plain(question.questionDescription, question.questionDescriptionContentType)
    if (detail.isNotEmpty()) AkiText(detail, AkiTextStyle.Body, tone = AkiTone.Muted)
    when (question) {
        is PostHogDisplayRatingQuestion -> RatingAnswer(question, (response as? PostHogSurveyResponse.Rating)?.rating) { onChange(PostHogSurveyResponse.Rating(it)) }
        is PostHogDisplayChoiceQuestion -> ChoiceAnswer(question, response, onChange)
        is PostHogDisplayLinkQuestion -> {}
        else -> TextAnswer((response as? PostHogSurveyResponse.Text)?.text.orEmpty()) { onChange(PostHogSurveyResponse.Text(it)) }
    }
}

private val EMOJI_3 = listOf("😞", "😐", "😊")
private val EMOJI_5 = listOf("😡", "🙁", "😐", "🙂", "😍")

/** Up to five values: large equal targets in one row (faces, or numbers). More: wrapped chips. The words for each end come from PostHog. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RatingAnswer(question: PostHogDisplayRatingQuestion, chosen: Int?, onChoose: (Int) -> Unit) {
    val values = (question.scaleLowerBound..question.scaleUpperBound).toList()
    val faces = if (question.ratingType == PostHogDisplaySurveyRatingType.EMOJI) (if (values.size <= 3) EMOJI_3 else EMOJI_5).takeIf { it.size == values.size } else null
    val spoken = listOf(Copy.Survey.emoji1, Copy.Survey.emoji2, Copy.Survey.emoji3, Copy.Survey.emoji4, Copy.Survey.emoji5)
    fun word(place: Int) = spoken[place * 4 / (values.size - 1).coerceAtLeast(1)]

    @Composable
    fun Target(place: Int, value: Int, modifier: Modifier, size: androidx.compose.ui.unit.Dp) {
        val on = chosen == value
        val grow by animateFloatAsState(if (on) 1.12f else 1f, tween(150), label = "grow")
        Box(modifier, contentAlignment = Alignment.Center) {
            Box(
                Modifier.size(size).graphicsLayer { scaleX = grow; scaleY = grow }
                    .background(if (on) Aki.colors.primary else Aki.colors.surface, CircleShape)
                    .akiPress(label = if (faces != null) word(place) else Copy.Survey.ratingLabel(value), role = Role.RadioButton, selected = on) { onChoose(value) },
                contentAlignment = Alignment.Center,
            ) {
                if (faces != null) AkiText(faces[place], AkiTextStyle.Title, align = TextAlign.Center)
                else AkiText(value.toString(), AkiTextStyle.BodyStrong, tone = if (on) AkiTone.OnPrimary else AkiTone.Text, align = TextAlign.Center)
            }
        }
    }

    if (values.size <= 5) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            values.forEachIndexed { place, value -> Target(place, value, Modifier.weight(1f), 56.dp) }
        }
        // The word for the chosen face sits under the row; the row keeps its room so nothing jumps.
        if (faces != null) AkiText(chosen?.let { word(values.indexOf(it)) }.orEmpty().ifEmpty { " " }, AkiTextStyle.BodyStrong, Modifier.fillMaxWidth(), tone = AkiTone.Muted, align = TextAlign.Center)
    } else {
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            values.forEachIndexed { place, value -> Target(place, value, Modifier, 48.dp) }
        }
    }
    if (faces == null && (!question.lowerBoundLabel.isNullOrBlank() || !question.upperBoundLabel.isNullOrBlank())) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            AkiText(question.lowerBoundLabel.orEmpty(), AkiTextStyle.Caption, Modifier.weight(1f), tone = AkiTone.Muted)
            AkiText(question.upperBoundLabel.orEmpty(), AkiTextStyle.Caption, Modifier.weight(1f), tone = AkiTone.Muted, align = TextAlign.End)
        }
    }
}

/** The choices as full-width rows: the chosen one is filled (single), or has a tick at its end (multiple). */
@Composable
private fun ChoiceAnswer(question: PostHogDisplayChoiceQuestion, response: PostHogSurveyResponse?, onChange: (PostHogSurveyResponse?) -> Unit) {
    val picked = when (response) {
        is PostHogSurveyResponse.SingleChoice -> listOfNotNull(response.selectedChoice)
        is PostHogSurveyResponse.MultipleChoice -> response.selectedChoices.orEmpty().filterNotNull()
        else -> emptyList()
    }
    if (question.isMultipleChoice) AkiText(Copy.Survey.pickMany, AkiTextStyle.Caption, tone = AkiTone.Muted)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (choice in question.choices) {
            val on = choice in picked
            Row(
                Modifier.fillMaxWidth().heightIn(min = 56.dp)
                    .background(if (on) Aki.colors.primary else Aki.colors.surface, RoundedCornerShape(Aki.thumbRadius))
                    .akiPress(role = if (question.isMultipleChoice) Role.Checkbox else Role.RadioButton, selected = on, squeeze = 0.98f) {
                        onChange(
                            if (question.isMultipleChoice) PostHogSurveyResponse.MultipleChoice(if (on) picked - choice else picked + choice)
                            else PostHogSurveyResponse.SingleChoice(choice),
                        )
                    }
                    .padding(horizontal = 18.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                AkiText(choice, AkiTextStyle.BodyStrong, Modifier.weight(1f), tone = if (on) AkiTone.OnPrimary else AkiTone.Text)
                if (question.isMultipleChoice) {
                    Box(
                        Modifier.size(24.dp).then(if (on) Modifier else Modifier.border(2.dp, Aki.colors.textMuted.copy(alpha = 0.5f), CircleShape)),
                        contentAlignment = Alignment.Center,
                    ) { if (on) AkiIcon("check-solid", size = 24.dp, tone = AkiTone.OnPrimary) }
                }
            }
        }
    }
}

/** A rounded field, four lines tall and growing to eight. When it takes the keyboard it is brought into view, above the buttons. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TextAnswer(text: String, onChange: (String) -> Unit) {
    val bring = remember { BringIntoViewRequester() }
    var focused by remember { mutableStateOf(false) }
    // The keyboard takes a moment to rise; once it has, the field is brought into view.
    LaunchedEffect(focused, text.length) { if (focused) { delay(250); bring.bringIntoView() } }
    BasicTextField(
        value = text,
        onValueChange = onChange,
        modifier = Modifier.fillMaxWidth().bringIntoViewRequester(bring).onFocusEvent { focused = it.isFocused }
            .semantics { contentDescription = Copy.Survey.answerHere }
            .background(Aki.colors.surface, RoundedCornerShape(Aki.thumbRadius)).padding(16.dp),
        textStyle = akiTextStyle(AkiTextStyle.Body, AkiTone.Text.color),
        cursorBrush = SolidColor(Aki.colors.text),
        minLines = 4,
        maxLines = 8,
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
        decorationBox = { field ->
            Box { if (text.isEmpty()) AkiText(Copy.Survey.answerPlaceholder, AkiTextStyle.Body, tone = AkiTone.Muted); field() }
        },
    )
}
