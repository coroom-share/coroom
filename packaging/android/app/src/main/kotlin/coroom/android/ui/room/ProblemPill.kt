package coroom.android.ui.room

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme
import kotlinx.coroutines.delay

internal const val TROUBLE_GAVE_UP = "reconnect_gave_up"

internal const val TROUBLE_CONTROLLER = "controller_disconnected"

internal val RoomUiState.problem: Int?
    get() = when {
        reconnecting != null || "connection_lost" in troubles -> R.string.problem_connection_lost
        "no_video" in troubles && !videoOff -> R.string.problem_no_video
        "audio_device_lost" in troubles -> R.string.problem_audio_lost
        else -> null
    }

@Composable
internal fun ProblemDim(state: RoomUiState) {
    AnimatedVisibility(visible = state.problem != null, enter = fadeIn(), exit = fadeOut()) {
        Box(modifier = Modifier.fillMaxSize().background(CoroomTheme.colors.scrim))
    }
}

@Composable
internal fun ProblemPill(state: RoomUiState, modifier: Modifier = Modifier) {
    val problem = state.problem
    AnimatedVisibility(visible = problem != null, modifier = modifier, enter = fadeIn(), exit = fadeOut()) {
        Row(
            modifier = Modifier
                .clip(MaterialTheme.shapes.extraLarge)
                .background(CoroomTheme.colors.overlayStrong)
                .padding(horizontal = 18.dp, vertical = 10.dp)
                .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            CoroomIcon(
                when (state.problem) {
                    R.string.problem_no_video -> R.drawable.ic_monitor_off
                    R.string.problem_audio_lost -> R.drawable.ic_circle_alert
                    else -> R.drawable.ic_wifi_off
                },
                contentDescription = null,
                tint = CoroomTheme.colors.caution,
                size = 18.dp,
            )
            Text(
                text = problem?.let { stringResource(it) }.orEmpty(),
                style = CoroomText.body,
                color = MaterialTheme.colorScheme.onSurface,
            )
        }
    }
}

@Composable
internal fun ControllerLostNotice(seq: Int, modifier: Modifier = Modifier) {
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(seq) {
        if (seq == 0) return@LaunchedEffect
        shown = true
        delay(CONTROLLER_LOST_MS)
        shown = false
    }
    AnimatedVisibility(visible = shown, modifier = modifier, enter = fadeIn(), exit = fadeOut()) {
        Text(
            text = stringResource(R.string.problem_controller_lost),
            style = CoroomText.supporting,
            color = MaterialTheme.colorScheme.onSurface,
            modifier = Modifier
                .clip(MaterialTheme.shapes.large)
                .background(CoroomTheme.colors.overlay)
                .padding(horizontal = 14.dp, vertical = 8.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
        )
    }
}

private const val CONTROLLER_LOST_MS = 4_000L
