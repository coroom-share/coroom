package coroom.android.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

enum class Tone { Neutral, Info, Success, Warning, Live, Error }

@Immutable
data class ToneColors(
    val container: Color,
    val content: Color,
    val supporting: Color,
    val lamp: Color,
)

@Composable
fun Tone.colors(): ToneColors {
    val scheme = MaterialTheme.colorScheme
    val extra = CoroomTheme.colors
    return when (this) {
        Tone.Neutral -> ToneColors(scheme.surfaceContainerHigh, scheme.onSurface, scheme.onSurfaceVariant, scheme.outline)
        Tone.Info -> ToneColors(scheme.primaryContainer, scheme.onPrimaryContainer, scheme.onPrimaryContainer, scheme.primary)
        Tone.Success -> ToneColors(
            extra.successContainer,
            extra.onSuccessContainer,
            extra.onSuccessContainer,
            extra.successDot,
        )
        Tone.Warning -> ToneColors(
            extra.warningContainer,
            extra.onWarningContainer,
            extra.onWarningContainer,
            extra.cautionDot,
        )
        Tone.Live -> ToneColors(extra.liveContainer, extra.onLiveContainer, extra.onLiveContainer, extra.live)
        Tone.Error -> ToneColors(scheme.errorContainer, scheme.onErrorContainer, scheme.onErrorContainer, scheme.error)
    }
}
