package coroom.android.ui.room

import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.TouchMode
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.Lamp
import coroom.android.ui.text
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme

@Composable
fun ConnectionPill(state: RoomUiState, onClick: () -> Unit, modifier: Modifier = Modifier, expanded: Boolean = true) {
    val colors = MaterialTheme.colorScheme
    val rtt = state.shownRttMs?.let { stringResource(R.string.unit_ms, formatNumber(it, 0)) } ?: stringResource(R.string.no_value)
    val route = routeText(state.shownRelayed)
    val media = if (state.videoOff) stringResource(R.string.room_voice_only) else state.codec?.takeIf { it.isNotBlank() }
    val detail = listOfNotNull(route, media).joinToString(" \u00B7 ")
    val quality = stringResource(
        when {
            state.reconnecting != null -> R.string.quality_reconnecting
            else -> when (state.quality) {
                LinkQuality.Excellent -> R.string.quality_excellent
                LinkQuality.Good -> R.string.quality_good
                LinkQuality.Acceptable -> R.string.quality_acceptable
                LinkQuality.Poor -> R.string.quality_poor
                null -> R.string.quality_unknown
            }
        },
    )
    val headline = when {
        state.reconnecting != null -> quality
        state.quality != null -> stringResource(R.string.pill_rtt_quality, rtt, quality)
        else -> rtt
    }
    val description = when {
        expanded -> stringResource(R.string.pill_description, quality, rtt, route)
        state.unreadChat -> stringResource(R.string.pill_description_collapsed_unread, quality, rtt)
        else -> stringResource(R.string.pill_description_collapsed, quality, rtt)
    }
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = modifier
            .defaultMinSize(minHeight = TOUCH_TARGET)
            .clickable(interactionSource = interaction, indication = null, role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Row(
            modifier = Modifier
                .heightIn(min = PILL_HEIGHT)
                .clip(CircleShape)
                .background(CoroomTheme.colors.overlay)
                .indication(interaction, LocalIndication.current)
                .padding(horizontal = 12.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Lamp(qualityColor(state))
            Text(
                text = headline,
                style = CoroomText.pill.copy(fontWeight = FontWeight.SemiBold),
                color = colors.onSurface,
            )
            AnimatedVisibility(visible = expanded) {
                Text(text = detail, style = CoroomText.pill, color = colors.onSurfaceVariant)
            }
            AnimatedVisibility(visible = !expanded && state.unreadChat, enter = fadeIn(), exit = fadeOut()) {
                Lamp(colors.error)
            }
        }
    }
}

@Composable
internal fun PermissionsChip(permissions: InputPermissions) {
    val text = when {
        permissions.gamepadSlot != null && permissions.keyboardMouse ->
            stringResource(R.string.permissions_all, permissions.gamepadSlot)
        permissions.gamepadSlot != null -> stringResource(R.string.permissions_pad, permissions.gamepadSlot)
        permissions.keyboardMouse -> stringResource(R.string.permissions_keyboard)
        else -> stringResource(R.string.permissions_watch)
    }
    val icon = when {
        permissions.gamepadSlot != null -> R.drawable.ic_gamepad_2
        permissions.keyboardMouse -> R.drawable.ic_keyboard
        else -> R.drawable.ic_info
    }
    OverlayChip(icon = icon, text = text)
}

@Composable
internal fun TouchModeChip(mode: TouchMode, modifier: Modifier = Modifier) {
    OverlayChip(
        icon = if (mode == TouchMode.Trackpad) R.drawable.ic_trackpad else R.drawable.ic_pointer,
        text = stringResource(if (mode == TouchMode.Trackpad) R.string.touch_trackpad else R.string.touch_direct),
        modifier = modifier,
    )
}

@Composable
private fun OverlayChip(@DrawableRes icon: Int, text: String, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .heightIn(min = PILL_HEIGHT)
            .clip(CircleShape)
            .background(CoroomTheme.colors.overlay)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        CoroomIcon(icon, contentDescription = null, size = 18.dp)
        Text(text = text, style = CoroomText.pill, color = MaterialTheme.colorScheme.onSurface)
    }
}
