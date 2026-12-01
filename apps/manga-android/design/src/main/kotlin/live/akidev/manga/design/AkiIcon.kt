package live.akidev.manga.design

import android.content.Context
import android.os.SystemClock
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.json.JSONObject
import kotlin.math.PI
import kotlin.math.sin

/**
 * An icon from our own set (design/icons): `name` is the outline, `name-solid` the filled one. It is drawn from the shared
 * `icons.json`, the same file the iOS app reads.
 * The soft tint inside the shapes is automatic: on for a muted or normal colour at 18 dp or more, off (line only) on yellow, over a
 * picture and when small. `duotone` forces it.
 *
 * Every icon has its own move (design/icons/motion.mjs): a door opens, a lid lifts, a knob slides. It plays once, never in a loop,
 * each time `play` goes up.
 */
@Composable
fun AkiIcon(name: String, modifier: Modifier = Modifier, size: Dp = 18.dp, tone: AkiTone = AkiTone.Text, duotone: Boolean? = null, play: Int = 0, playOnAppear: Boolean = false) {
    val tinted = duotone ?: (size.value >= 18f && tone != AkiTone.OnPrimary && tone != AkiTone.OnMedia)
    val icons = AkiIcons.get(LocalContext.current)
    val parts = icons.all[name] ?: error("No icon called $name")
    // 0 at rest. A play runs it to 1 and puts it back to 0 (every move looks the same at both ends).
    val progress = remember { Animatable(0f) }
    var seen by remember { mutableStateOf(if (playOnAppear) 0 else play) }
    LaunchedEffect(play) {
        val before = seen
        seen = play
        if (play <= before) return@LaunchedEffect
        progress.animateTo(1f, tween(700, easing = LinearEasing))
        progress.snapTo(0f)
    }
    val color = tone.color
    Canvas(modifier.size(size)) {
        scale(this.size.width / 24f, this.size.width / 24f, pivot = Offset.Zero) {
            val line = Stroke(icons.width, cap = StrokeCap.Round, join = StrokeJoin.Round)
            // The tints go first, under every line.
            for (pass in 0..1) for (part in parts) {
                if (pass == 0 && !(tinted && part.tint)) continue
                val local = ((progress.value - part.delay) / part.span).coerceIn(0f, 1f)
                val w = part.shape.value(local)
                val breath = part.bs * sin(PI.toFloat() * local)
                val pivot = Offset(part.pivotX, part.pivotY)
                withTransform({
                    translate(part.x * w, part.y * w)
                    rotate(part.rotate * w, pivot)
                    scale(1f + part.sx * w + breath, 1f + part.sy * w + breath, pivot)
                }) {
                    when {
                        pass == 0 -> drawPath(part.path, color.copy(alpha = icons.tint))
                        part.kind == "stroke" -> drawPath(part.path, color, style = line)
                        part.kind == "solid" -> { drawPath(part.path, color); drawPath(part.path, color, style = line) }
                        else -> drawPath(part.path, color)
                    }
                }
            }
        }
    }
}

/** One part of an icon and its move. Numbers are in the 24-unit icon grid. */
internal class AkiIconPart(
    val kind: String, val tint: Boolean, val path: Path, val pivotX: Float, val pivotY: Float, val rotate: Float,
    val sx: Float, val sy: Float, val bs: Float, val x: Float, val y: Float, val shape: AkiMoveShape, val delay: Float, val span: Float,
)

internal enum class AkiMoveShape {
    /** Out and back. */
    Bump,
    /** Swings both ways and settles. */
    Wave,
    /** Eases through a turn, which looks like rest at the end. */
    Turn;

    fun value(p: Float): Float = when (this) {
        Bump -> sin(PI.toFloat() * p)
        Wave -> sin(2f * PI.toFloat() * p) * (1f - p)
        Turn -> p * p * (3f - 2f * p)
    }
}

/** Every icon, read once from `icons.json` (design/icons/data, packed into the app as an asset). */
internal class AkiIcons private constructor(val tint: Float, val width: Float, val all: Map<String, List<AkiIconPart>>) {
    companion object {
        @Volatile private var cached: AkiIcons? = null

        fun get(context: Context): AkiIcons = cached ?: synchronized(this) { cached ?: read(context).also { cached = it } }

        private fun read(context: Context): AkiIcons {
            val root = JSONObject(context.applicationContext.assets.open("icons.json").bufferedReader().use { it.readText() })
            val icons = root.getJSONObject("icons")
            val all = icons.keys().asSequence().associateWith { icon ->
                val list = icons.getJSONArray(icon)
                List(list.length()) { i ->
                    val p = list.getJSONObject(i)
                    val pivot = p.getJSONArray("pivot")
                    val kind = p.getString("k")
                    val path = PathParser().parsePathString(p.getString("d")).toPath()
                    if (kind == "fill") path.fillType = PathFillType.EvenOdd
                    AkiIconPart(
                        kind = kind, tint = p.getBoolean("tint"), path = path, pivotX = pivot.getDouble(0).toFloat(), pivotY = pivot.getDouble(1).toFloat(),
                        rotate = p.getDouble("rotate").toFloat(), sx = p.getDouble("sx").toFloat(), sy = p.getDouble("sy").toFloat(), bs = p.getDouble("bs").toFloat(),
                        x = p.getDouble("x").toFloat(), y = p.getDouble("y").toFloat(),
                        shape = AkiMoveShape.valueOf(p.getString("shape").replaceFirstChar { it.uppercase() }),
                        delay = p.getDouble("delay").toFloat(), span = p.getDouble("span").toFloat(),
                    )
                }
            }
            return AkiIcons(root.getDouble("tint").toFloat(), root.getDouble("width").toFloat(), all)
        }
    }
}

/**
 * Counts the presses of buttons that have an icon, by name, outside the buttons themselves. A button is often rebuilt the moment it is
 * pressed (the screen it sits on changes), and a counter kept inside it would start again from 0 and lose the move.
 */
internal object AkiPlays {
    private val counts = mutableStateMapOf<String, Int>()
    private val last = HashMap<String, Long>()

    fun press(key: String) {
        counts[key] = (counts[key] ?: 0) + 1
        last[key] = SystemClock.uptimeMillis()
    }

    fun count(key: String): Int = counts[key] ?: 0

    /** True just after a press: a button rebuilt right now should carry on with the move. */
    fun isRecent(key: String): Boolean = SystemClock.uptimeMillis() - (last[key] ?: 0L) < 500
}
