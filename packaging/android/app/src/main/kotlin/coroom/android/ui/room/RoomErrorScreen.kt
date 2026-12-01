package coroom.android.ui.room

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.Account
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.PrimaryButton
import coroom.android.ui.components.SecondaryButton
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme

@Composable
fun RoomErrorScreen(error: String, wasInRoom: Boolean, onHome: () -> Unit, onRetry: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background)
            .safeDrawingPadding()
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier.widthIn(max = 480.dp).fillMaxWidth().semantics { liveRegion = LiveRegionMode.Assertive },
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier.size(48.dp).background(colors.errorContainer, MaterialTheme.shapes.medium),
                contentAlignment = Alignment.Center,
            ) {
                CoroomIcon(R.drawable.ic_triangle_alert, contentDescription = null, tint = colors.onErrorContainer, size = 24.dp)
            }
            Text(
                text = stringResource(if (wasInRoom) R.string.room_error_title_ended else R.string.room_error_title),
                style = CoroomText.screenTitle,
                color = colors.onSurface,
            )
            Text(text = error, style = CoroomText.body, color = colors.onSurfaceVariant)
            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
            ) {
                SecondaryButton(text = stringResource(R.string.room_error_home), onClick = onHome)
                PrimaryButton(
                    text = stringResource(if (wasInRoom) R.string.room_error_rejoin else R.string.action_retry),
                    onClick = onRetry,
                    icon = R.drawable.ic_refresh_cw,
                )
            }
        }
    }
}

@Preview(name = "Joining", widthDp = 844, heightDp = 390)
@Composable
private fun JoiningPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        JoiningScreen(
            state = RoomUiState(
                code = "K7Q2MZ",
                hostName = "Bea",
                self = Account(username = "ana", displayName = "Ana", userId = 1),
                relayed = false,
                steps = mapOf(
                    JoinStep.Server to StepState.Done,
                    JoinStep.Path to StepState.Done,
                    JoinStep.Probe to StepState.Active,
                    JoinStep.Keys to StepState.Pending,
                ),
            ),
            onCancel = {},
        )
    }
}

@Preview(name = "Could not join", widthDp = 844, heightDp = 390)
@Composable
private fun RoomErrorPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        RoomErrorScreen(
            error = "There is no direct path to the host and the server has no relay enabled. " +
                "Ask the server admin to enable it, or try from another network.",
            wasInRoom = false,
            onHome = {},
            onRetry = {},
        )
    }
}
