package coroom.android.ui.room

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.PrimaryButton
import coroom.android.ui.components.SeatRow
import coroom.android.ui.text
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme
import kotlinx.coroutines.delay

@Composable
internal fun VideoOffView(state: RoomUiState, onTurnOn: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val backdrop = CoroomTheme.colors.videoBackdrop
    val hostName = state.hostName
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(backdrop)
            .pointerInput(Unit) { detectTapGestures { } }
            .semantics { liveRegion = LiveRegionMode.Polite },
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .widthIn(max = 440.dp)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp, vertical = 16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (state.members.isNotEmpty()) {
                SeatRow(occupants = roomSeats(state), modifier = Modifier.padding(bottom = 8.dp), lampRing = backdrop)
            } else {
                Box(
                    modifier = Modifier.size(56.dp).background(colors.surfaceContainerHigh, MaterialTheme.shapes.large),
                    contentAlignment = Alignment.Center,
                ) {
                    CoroomIcon(R.drawable.ic_monitor_off, contentDescription = null, tint = colors.onSurfaceVariant, size = 28.dp)
                }
            }
            Text(
                text = stringResource(R.string.room_video_off_title),
                style = CoroomText.cardTitle,
                color = colors.onSurface,
            )
            Text(
                text = hostName?.let { stringResource(R.string.room_video_off_body, it) }
                    ?: stringResource(R.string.room_video_off_body_no_name),
                style = CoroomText.supporting,
                color = colors.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
            PrimaryButton(
                text = stringResource(R.string.room_video_on),
                onClick = onTurnOn,
                modifier = Modifier.padding(top = 8.dp),
                icon = R.drawable.ic_monitor,
            )
        }
    }
}

@Composable
internal fun NoticeToast(state: RoomUiState, onClear: (Int) -> Unit, modifier: Modifier = Modifier) {
    val reconnecting = state.reconnecting
    val notice = state.notice
    LaunchedEffect(state.noticeSeq) {
        if (notice != null) {
            delay(NOTICE_MS)
            onClear(state.noticeSeq)
        }
    }
    val text = when {
        reconnecting != null && reconnecting.retryInMs > 0 -> stringResource(
            R.string.room_reconnecting_in,
            ((reconnecting.retryInMs + 999) / 1000).toInt(),
            reconnecting.attempt,
            reconnecting.of,
        )
        reconnecting != null -> stringResource(R.string.room_reconnecting, reconnecting.attempt, reconnecting.of)
        notice != null -> notice.text()
        else -> null
    }
    AnimatedVisibility(
        visible = text != null,
        modifier = modifier,
        enter = slideInVertically { -it } + fadeIn(),
        exit = slideOutVertically { -it } + fadeOut(),
    ) {
        Column(
            modifier = Modifier
                .clip(MaterialTheme.shapes.large)
                .background(CoroomTheme.colors.overlay)
                .padding(horizontal = 16.dp, vertical = 8.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                CoroomIcon(
                    if (reconnecting != null) R.drawable.ic_wifi_off else R.drawable.ic_info,
                    contentDescription = null,
                    tint = if (reconnecting != null) CoroomTheme.colors.caution else CoroomTheme.colors.success,
                    size = 18.dp,
                )
                Text(text = text.orEmpty(), style = CoroomText.supporting, color = MaterialTheme.colorScheme.onSurface)
            }
            if (reconnecting != null && reconnecting.reason.isNotBlank()) {
                Text(
                    text = reconnecting.reason,
                    style = CoroomText.label,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
fun SidePanel(
    title: String,
    width: Dp,
    closeDescription: String,
    onClose: () -> Unit,
    content: @Composable BoxScope.() -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    Column(
        modifier = Modifier
            .fillMaxHeight()
            .width(width)
            .clip(RoundedCornerShape(topStart = 28.dp, bottomStart = 28.dp))
            .background(colors.surfaceContainer)
            .pointerInput(Unit) { detectTapGestures { } }
            .windowInsetsPadding(WindowInsets.displayCutout)
            .padding(start = 20.dp, end = 12.dp, top = 8.dp, bottom = 12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = title,
                style = CoroomText.cardTitle,
                color = colors.onSurface,
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = onClose) {
                CoroomIcon(R.drawable.ic_x, contentDescription = closeDescription)
            }
        }
        Box(modifier = Modifier.weight(1f).padding(end = 8.dp), content = content)
    }
}

private const val NOTICE_MS = 4_000L
