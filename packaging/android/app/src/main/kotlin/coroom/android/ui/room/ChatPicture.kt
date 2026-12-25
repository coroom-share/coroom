package coroom.android.ui.room

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.ChatImage
import coroom.android.bridge.ChatMessage
import coroom.android.bridge.ImageProgress
import coroom.android.bridge.ImageState
import coroom.android.bridge.OutgoingImage
import coroom.android.ui.components.Picture
import coroom.android.ui.components.pressable
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

@Composable
internal fun imageDescription(message: ChatMessage): String =
    if (message.own) stringResource(R.string.chat_image_yours) else stringResource(R.string.chat_image_from, message.name)

@Composable
internal fun MessagePicture(message: ChatMessage, image: ChatImage, progress: ImageProgress, playing: Boolean, actions: ChatActions) {
    var attempt by remember(image.id) { mutableIntStateOf(0) }
    var broken by remember(image.id, progress.state, attempt) { mutableStateOf(false) }
    val state = if (broken) ImageState.Failed else progress.state
    val fetch = {
        if (broken) attempt += 1
        actions.onFetch(image.id)
    }
    val description = imageDescription(message)
    val box = remember(image.width, image.height) { pictureBox(image.width, image.height) }
    val onClick = when (state) {
        ImageState.Ready -> ({ actions.onView(image.id) })
        ImageState.Waiting -> fetch
        else -> null
    }
    val label = stringResource(if (state == ImageState.Ready) R.string.chat_image_open else R.string.chat_image_load)
    Box(
        modifier = Modifier
            .padding(top = 4.dp)
            .size(box)
            .then(
                if (onClick == null) {
                    Modifier.clip(MaterialTheme.shapes.small).semantics {
                        contentDescription = description
                        if (state == ImageState.Fetching) progressBarRangeInfo = progress.range()
                    }
                } else {
                    Modifier.pressable(description, MaterialTheme.shapes.small, label, onClick)
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        key(attempt) {
            Picture(
                image = image,
                side = image.sideFor(box),
                decoded = progress.state == ImageState.Ready,
                playing = playing,
                contentScale = ContentScale.Crop,
                modifier = Modifier.matchParentSize(),
                onBroken = { broken = true },
            )
        }
        when (state) {
            ImageState.Waiting -> ProgressRing(fraction = null, icon = R.drawable.ic_download)
            ImageState.Fetching -> ProgressRing(fraction = progress.fraction, icon = null)
            else -> Unit
        }
    }
    when (state) {
        ImageState.Failed -> PictureFailure(stringResource(R.string.chat_image_not_loaded), message.own) {
            NoteButton(stringResource(R.string.action_retry), message.own, fetch)
        }
        ImageState.Gone -> Text(
            text = stringResource(R.string.chat_image_gone),
            style = CoroomText.label,
            color = if (message.own) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(top = 4.dp),
        )
        else -> Unit
    }
}

@Composable
internal fun LeavingPicture(out: OutgoingImage, progress: ImageProgress, actions: ChatActions) {
    val failed = progress.state == ImageState.Failed
    val description = stringResource(R.string.chat_image_yours)
    val box = remember(out.image.width, out.image.height) { pictureBox(out.image.width, out.image.height) }
    val remove = { actions.onRemove(out.key) }
    Box(
        modifier = Modifier
            .padding(top = 4.dp)
            .size(box)
            .clip(MaterialTheme.shapes.small)
            .background(CoroomTheme.colors.videoBackdrop),
        contentAlignment = Alignment.Center,
    ) {
        Picture(
            image = out.image,
            side = out.image.sideFor(box),
            decoded = true,
            playing = false,
            contentScale = ContentScale.Crop,
            modifier = Modifier.matchParentSize().semantics {
                contentDescription = description
                if (!failed) progressBarRangeInfo = progress.range()
            },
            alpha = DIMMED,
        )
        if (!failed) {
            ProgressRing(
                fraction = progress.fraction,
                icon = R.drawable.ic_x,
                modifier = Modifier.pressable(stringResource(R.string.chat_image_cancel), CircleShape, onClick = remove),
            )
        }
    }
    if (failed) {
        PictureFailure(out.error ?: stringResource(R.string.image_not_sent), own = true) {
            NoteButton(stringResource(R.string.action_retry), own = true) { actions.onRetry(out.key) }
            NoteButton(stringResource(R.string.chat_image_remove), own = true, remove)
        }
    }
}

@Composable
internal fun ChatImage.sideFor(box: DpSize): Int = with(LocalDensity.current) {
    val cover = max(box.width.toPx() / width, box.height.toPx() / height)
    (max(width, height) * min(cover, 1f)).roundToInt()
}

private fun ImageProgress.range() = ProgressBarRangeInfo(fraction, 0f..1f)

private fun pictureBox(width: Int, height: Int): DpSize {
    val scale = min(1f, min(MAX_WIDTH / width, MAX_HEIGHT / height))
    return DpSize((width * scale).coerceAtLeast(MIN_SIDE).dp, (height * scale).coerceAtLeast(MIN_SIDE).dp)
}

private const val DIMMED = 0.45f
private const val MAX_WIDTH = 200f
private const val MAX_HEIGHT = 173f
private const val MIN_SIDE = 72f
