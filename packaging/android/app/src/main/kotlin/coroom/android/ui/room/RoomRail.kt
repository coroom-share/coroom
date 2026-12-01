package coroom.android.ui.room

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonColors
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.TouchMode
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.Lamp
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun RoomRail(state: RoomUiState, actions: RoomActions, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    BoxWithConstraints(
        modifier = modifier
            .fillMaxHeight()
            .width(RAIL_WIDTH)
            .clip(MaterialTheme.shapes.extraLarge)
            .background(CoroomTheme.colors.overlayStrong),
    ) {
        val gap = ((maxHeight - RAIL_PADDING * 2 - TOUCH_TARGET * RAIL_BUTTONS) / (RAIL_BUTTONS - 1)).coerceAtLeast(0.dp)
        Column(
            modifier = Modifier
                .fillMaxHeight()
                .verticalScroll(rememberScrollState())
                .padding(vertical = RAIL_PADDING),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(gap),
        ) {
            RailToggle(
                icon = if (state.micMuted) R.drawable.ic_mic_off else R.drawable.ic_mic,
                description = stringResource(R.string.rail_mic),
                checked = !state.micMuted,
                onClick = actions.onToggleMic,
            )
            RailToggle(
                icon = if (state.videoOff) R.drawable.ic_monitor_off else R.drawable.ic_monitor,
                description = stringResource(R.string.rail_video),
                checked = !state.videoOff,
                onClick = actions.onToggleVideo,
            )
            val paused = stringResource(R.string.rail_paused_without_video)
            RailToggle(
                icon = R.drawable.ic_keyboard,
                description = if (state.videoOff) paused else stringResource(R.string.rail_keyboard),
                checked = state.keyboardVisible,
                onClick = actions.onToggleKeyboard,
                enabled = !state.videoOff,
            )
            RailButton(
                icon = if (state.touchMode == TouchMode.Trackpad) R.drawable.ic_trackpad else R.drawable.ic_pointer,
                description = if (state.videoOff) paused else stringResource(R.string.rail_touch_mode),
                onClick = actions.onCycleTouchMode,
                enabled = !state.videoOff,
            )
            Box {
                RailButton(
                    icon = R.drawable.ic_message_square,
                    description = stringResource(if (state.unreadChat) R.string.rail_chat_unread else R.string.rail_chat),
                    onClick = { actions.onTogglePanel(Panel.Chat) },
                )
                if (state.unreadChat) {
                    Lamp(
                        color = colors.error,
                        modifier = Modifier.align(Alignment.TopEnd).padding(top = 8.dp, end = 8.dp),
                        size = 10.dp,
                    )
                }
            }
            RailButton(
                icon = R.drawable.ic_activity,
                description = stringResource(R.string.rail_connection),
                onClick = { actions.onTogglePanel(Panel.Connection) },
            )
            RailButton(
                icon = R.drawable.ic_log_out,
                description = stringResource(R.string.rail_leave),
                onClick = { actions.onAskLeave(true) },
                colors = IconButtonDefaults.filledIconButtonColors(
                    containerColor = colors.errorContainer,
                    contentColor = colors.onErrorContainer,
                ),
            )
        }
    }
}

@Composable
private fun RailButton(
    @DrawableRes icon: Int,
    description: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    colors: IconButtonColors = IconButtonDefaults.iconButtonColors(contentColor = MaterialTheme.colorScheme.onSurface),
) {
    IconButton(onClick = onClick, enabled = enabled, colors = colors) {
        CoroomIcon(icon, contentDescription = description, tint = LocalContentColor.current)
    }
}

@Composable
private fun RailToggle(
    @DrawableRes icon: Int,
    description: String,
    checked: Boolean,
    onClick: () -> Unit,
    enabled: Boolean = true,
) {
    val scheme = MaterialTheme.colorScheme
    IconToggleButton(
        checked = checked,
        onCheckedChange = { onClick() },
        enabled = enabled,
        colors = IconButtonDefaults.iconToggleButtonColors(
            contentColor = scheme.onSurface,
            checkedContainerColor = scheme.primaryContainer,
            checkedContentColor = scheme.onPrimaryContainer,
        ),
    ) {
        CoroomIcon(icon, contentDescription = description, tint = LocalContentColor.current)
    }
}

private const val RAIL_BUTTONS = 7

internal val TOUCH_TARGET = 48.dp

internal val PILL_HEIGHT = 36.dp

private val RAIL_WIDTH = 64.dp

private val RAIL_PADDING = 4.dp

internal val RAIL_MARGIN = 4.dp
