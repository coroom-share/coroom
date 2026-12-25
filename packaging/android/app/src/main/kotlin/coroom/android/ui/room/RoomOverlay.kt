package coroom.android.ui.room

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.ui.text
import coroom.android.ui.theme.CoroomTheme

class RoomActions(
    val onToggleMic: () -> Unit,
    val onToggleKeyboard: () -> Unit,
    val onCycleTouchMode: () -> Unit,
    val onTogglePanel: (Panel) -> Unit,
    val onClosePanel: () -> Unit,
    val onAskLeave: (Boolean) -> Unit,
    val onLeave: () -> Unit,
    val onClearNotice: (Int) -> Unit,
    val onRevealOverlay: () -> Unit,
    val onShareLog: () -> Unit,
    val chat: ChatActions,
    val onToggleVideo: () -> Unit = {},
)

@Composable
fun RoomOverlay(state: RoomUiState, actions: RoomActions) {
    val viewing = state.viewing != null
    val notices = remember { movableContentOf<RoomUiState, RoomActions> { shown, act -> RoomNotices(shown, act) } }
    Box(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .then(if (viewing) Modifier.clearAndSetSemantics { } else Modifier)
                .focusProperties { onEnter = { if (viewing) cancelFocusChange() } }
                .focusGroup(),
        ) {
            RoomLayers(state, actions) { if (!viewing) notices(state, actions) }
        }
        AnimatedVisibility(visible = viewing, enter = fadeIn(), exit = fadeOut()) {
            ImageViewer(state, actions.chat)
        }
        if (viewing) notices(state, actions)
    }
    if (state.confirmLeave) LeaveDialog(actions)
}

@Composable
private fun RoomNotices(state: RoomUiState, actions: RoomActions) {
    Box(modifier = Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout)) {
        ProblemPill(state, Modifier.align(Alignment.Center))
        ControllerLostNotice(state.padLostSeq, Modifier.align(Alignment.BottomEnd).padding(end = 14.dp, bottom = 12.dp))
        NoticeToast(state, actions.onClearNotice, Modifier.align(Alignment.TopCenter).padding(top = 12.dp))
    }
}

@Composable
private fun RoomLayers(state: RoomUiState, actions: RoomActions, notices: @Composable () -> Unit) {
    val panelOpen = state.panel != Panel.None
    val overlayVisible = state.overlayVisible
    Box(modifier = Modifier.fillMaxSize()) {
        AnimatedVisibility(visible = state.videoOff, enter = fadeIn(), exit = fadeOut()) {
            VideoOffView(state, onTurnOn = actions.onToggleVideo)
        }
        AnimatedVisibility(visible = panelOpen, enter = fadeIn(), exit = fadeOut()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(CoroomTheme.colors.scrim)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        onClick = actions.onClosePanel,
                    ),
            )
        }

        ProblemDim(state)
        Box(modifier = Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout)) {
            Row(
                modifier = Modifier.align(Alignment.TopStart).padding(start = 14.dp, top = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ConnectionPill(
                    state,
                    expanded = overlayVisible,
                    onClick = { if (overlayVisible) actions.onTogglePanel(Panel.Connection) else actions.onRevealOverlay() },
                )
                val permissions = state.permissions
                AnimatedVisibility(visible = overlayVisible && permissions != null, enter = fadeIn(), exit = fadeOut()) {
                    permissions?.let { PermissionsChip(it) }
                }
            }

            AnimatedVisibility(
                visible = overlayVisible && !panelOpen && !state.videoOff,
                modifier = Modifier.align(Alignment.BottomStart).padding(start = 14.dp, bottom = 12.dp),
                enter = slideInVertically { it } + fadeIn(),
                exit = slideOutVertically { it } + fadeOut(),
            ) {
                TouchModeChip(state.touchMode)
            }
            AnimatedVisibility(
                visible = overlayVisible && !panelOpen,
                modifier = Modifier.align(Alignment.CenterEnd).padding(end = 12.dp, top = RAIL_MARGIN, bottom = RAIL_MARGIN),
                enter = slideInHorizontally { it } + fadeIn(),
                exit = slideOutHorizontally { it } + fadeOut(),
            ) {
                RoomRail(state, actions)
            }
        }
        notices()

        AnimatedVisibility(
            visible = state.panel == Panel.Connection,
            modifier = Modifier.align(Alignment.CenterEnd),
            enter = slideInHorizontally { it } + fadeIn(),
            exit = slideOutHorizontally { it } + fadeOut(),
        ) {
            ConnectionPanel(state, onClose = actions.onClosePanel, onShareLog = actions.onShareLog)
        }
        AnimatedVisibility(
            visible = state.panel == Panel.Chat,
            modifier = Modifier.align(Alignment.CenterEnd),
            enter = slideInHorizontally { it } + fadeIn(),
            exit = slideOutHorizontally { it } + fadeOut(),
        ) {
            ChatPanel(state, actions.chat, onClose = actions.onClosePanel)
        }
    }
}

@Composable
private fun LeaveDialog(actions: RoomActions) {
    AlertDialog(
        onDismissRequest = { actions.onAskLeave(false) },
        title = { Text(stringResource(R.string.leave_title)) },
        text = { Text(stringResource(R.string.leave_body)) },
        confirmButton = {
            TextButton(onClick = actions.onLeave) {
                Text(stringResource(R.string.leave_confirm), color = MaterialTheme.colorScheme.error)
            }
        },
        dismissButton = {
            TextButton(onClick = { actions.onAskLeave(false) }) { Text(stringResource(R.string.leave_stay)) }
        },
    )
}

@Composable
internal fun qualityColor(state: RoomUiState): Color = when {
    state.reconnecting != null -> CoroomTheme.colors.cautionDot
    else -> when (state.quality) {
        LinkQuality.Excellent, LinkQuality.Good -> CoroomTheme.colors.successDot
        LinkQuality.Acceptable -> CoroomTheme.colors.cautionDot
        LinkQuality.Poor -> MaterialTheme.colorScheme.error
        null -> MaterialTheme.colorScheme.outline
    }
}

@Composable
internal fun routeText(relayed: Boolean?): String = stringResource(
    when (relayed) {
        true -> R.string.route_relay_short
        false -> R.string.route_direct_short
        null -> R.string.route_unknown_short
    },
)
