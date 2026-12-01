package coroom.android.ui.components

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coroom.android.ui.theme.CoroomText

@Immutable
data class SeatOccupant(
    val name: String,
    val seed: Long,
    val user: Long? = null,
    val avatar: Long? = null,
    val lamp: Color? = null,
    val role: String? = null,
) {
    val identity: Any get() = user ?: name
}

@Composable
fun SeatRow(
    occupants: List<SeatOccupant>,
    modifier: Modifier = Modifier,
    seatSize: Dp = 44.dp,
    ownSeat: Boolean = false,
    ownSeatColor: Color = LocalContentColor.current,
    showLabels: Boolean = true,
    lampRing: Color = MaterialTheme.colorScheme.surfaceContainerLow,
) {
    val seats = if (ownSeat) occupants.size + 1 else occupants.size
    Row(
        modifier = modifier.horizontalScroll(rememberScrollState()).padding(end = SEAT_ROW_END),
        horizontalArrangement = Arrangement.spacedBy(SEAT_GAP),
        verticalAlignment = Alignment.Top,
    ) {
        repeat(seats) { index ->
            Seat(
                occupant = occupants.getOrNull(index),
                size = seatSize,
                ownSeatColor = ownSeatColor,
                showLabel = showLabels,
                lampRing = lampRing,
            )
        }
    }
}

@Composable
private fun Seat(occupant: SeatOccupant?, size: Dp, ownSeatColor: Color, showLabel: Boolean, lampRing: Color) {
    val colors = MaterialTheme.colorScheme
    val current by rememberUpdatedState(occupant)
    val shownIdentity: Any = occupant?.identity ?: OwnSeatIdentity
    val description = if (occupant != null && showLabel) {
        listOfNotNull(occupant.name, occupant.role).joinToString(", ")
    } else {
        null
    }
    val seatModifier = Modifier.width(if (showLabel) size + SEAT_LABEL_MARGIN else size)
    Column(
        modifier = when {
            occupant == null -> seatModifier
            description != null -> seatModifier.clearAndSetSemantics { contentDescription = description }
            else -> seatModifier.clearAndSetSemantics { }
        },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Crossfade(targetState = shownIdentity, animationSpec = tween(SEAT_FADE_MS), label = "seat") { identity ->
            val seated = current
            if (identity == OwnSeatIdentity) {
                OwnSeat(size = size, color = ownSeatColor)
            } else if (seated != null && seated.identity == identity) {
                Avatar(
                    name = seated.name,
                    seed = seated.seed,
                    size = size,
                    user = seated.user,
                    avatar = seated.avatar,
                    lamp = seated.lamp,
                    lampRing = lampRing,
                )
            }
        }
        if (occupant != null && showLabel) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    text = occupant.name,
                    style = CoroomText.label,
                    color = colors.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center,
                )
                if (occupant.role != null) {
                    Text(
                        text = occupant.role,
                        style = CoroomText.label,
                        color = colors.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        textAlign = TextAlign.Center,
                    )
                }
            }
        }
    }
}

private object OwnSeatIdentity

private val SEAT_GAP = 8.dp
private val SEAT_ROW_END = 2.dp

private val SEAT_LABEL_MARGIN = 20.dp

private const val SEAT_FADE_MS = 220
