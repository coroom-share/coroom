package coroom.android.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.container
import coroom.android.ui.theme.CoroomTheme
import coroom.android.ui.theme.SeatShape
import kotlin.math.absoluteValue

@Composable
fun Avatar(
    name: String,
    seed: Long,
    modifier: Modifier = Modifier,
    size: Dp = 40.dp,
    offline: Boolean = false,
    user: Long? = null,
    avatar: Long? = null,
    lamp: Color? = null,
    lampRing: Color = MaterialTheme.colorScheme.surfaceContainerLow,
) {
    val colors = CoroomTheme.colors
    val (background, foreground) = if (offline) {
        colors.avatarOffline
    } else {
        colors.avatarPairs[(seed % colors.avatarPairs.size).toInt().absoluteValue]
    }
    val initial = name.trim().firstOrNull()?.uppercaseChar()?.toString() ?: "?"
    val density = LocalDensity.current
    val initialSize = with(density) { (size * INITIAL_SCALE).toSp() }
    val image = if (user != null && avatar != null && !LocalInspectionMode.current) {
        val sidePx = with(density) { size.roundToPx() }.coerceAtLeast(1)
        val repository = LocalContext.current.container.repository
        val retry by repository.avatarRetry.collectAsState()
        val loaded by produceState(AvatarImages.cached(user, avatar, sidePx), user, avatar, sidePx, retry) {
            if (value == null) value = AvatarImages.load(repository, user, avatar, sidePx)
        }
        loaded
    } else {
        null
    }
    Box(modifier = modifier.size(size).clearAndSetSemantics { }) {
        Box(
            modifier = Modifier.matchParentSize().clip(SeatShape).background(background),
            contentAlignment = Alignment.Center,
        ) {
            if (image != null) {
                Image(
                    bitmap = image,
                    contentDescription = null,
                    modifier = Modifier.matchParentSize(),
                    contentScale = ContentScale.Crop,
                    alpha = if (offline) OFFLINE_ALPHA else 1f,
                    colorFilter = if (offline) GRAYSCALE else null,
                )
            } else {
                Text(
                    text = initial,
                    color = foreground,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = initialSize,
                    lineHeight = initialSize,
                    maxLines = 1,
                )
            }
        }
        if (lamp != null) {
            SeatLamp(
                color = lamp,
                ring = lampRing,
                seat = size,
                modifier = Modifier.align(Alignment.BottomEnd).offset(x = LAMP_OVERHANG, y = LAMP_OVERHANG),
            )
        }
    }
}

@Composable
private fun SeatLamp(color: Color, ring: Color, seat: Dp, modifier: Modifier = Modifier) {
    val animated by animateColorAsState(targetValue = color, label = "seat-lamp")
    Box(
        modifier = modifier
            .size((seat * LAMP_SCALE).coerceAtLeast(LAMP_MIN))
            .background(ring, CircleShape)
            .padding(LAMP_RING)
            .background(animated, CircleShape),
    )
}

@Composable
fun OwnSeat(modifier: Modifier = Modifier, size: Dp = 40.dp, color: Color = LocalContentColor.current) {
    val description = stringResource(R.string.seat_own)
    Box(
        modifier = modifier
            .size(size)
            .border(OWN_SEAT_BORDER, color, SeatShape)
            .clearAndSetSemantics { contentDescription = description },
    )
}

private const val INITIAL_SCALE = 0.4f

private const val LAMP_SCALE = 0.3f

private val LAMP_MIN = 12.dp

private val LAMP_RING = 2.dp

private val LAMP_OVERHANG = 2.dp

private val OWN_SEAT_BORDER = 1.5.dp

private const val OFFLINE_ALPHA = 0.6f

private val GRAYSCALE = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0f) })
