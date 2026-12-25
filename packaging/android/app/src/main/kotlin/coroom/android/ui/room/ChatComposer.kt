package coroom.android.ui.room

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.ChatImage
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.Picture
import coroom.android.ui.components.PillTextField
import coroom.android.ui.components.pressable
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun ChatComposer(tray: List<TrayTile>, cramped: Boolean, actions: ChatActions) {
    var draft by actions.draft
    val ready = tray.all { it.image != null } && (draft.isNotBlank() || tray.isNotEmpty())
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (tray.isNotEmpty()) Tray(tray, if (cramped) SMALL_THUMB else THUMB, actions.onRemove)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            IconButton(onClick = actions.onAttach) {
                CoroomIcon(R.drawable.ic_image, contentDescription = stringResource(R.string.chat_attach))
            }
            PillTextField(
                value = draft,
                onValueChange = { draft = it },
                placeholder = stringResource(R.string.chat_placeholder),
                modifier = Modifier.weight(1f).padding(end = 4.dp),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                onImeAction = { if (ready) actions.onSend() },
            )
            FilledIconButton(onClick = actions.onSend, enabled = ready) {
                CoroomIcon(
                    R.drawable.ic_send,
                    contentDescription = stringResource(R.string.chat_send),
                    tint = LocalContentColor.current,
                    size = 20.dp,
                )
            }
        }
    }
}

@Composable
private fun Tray(tiles: List<TrayTile>, thumb: Dp, onRemove: (Long) -> Unit) {
    Row(
        modifier = Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        tiles.forEachIndexed { index, tile ->
            key(tile.key) {
                TrayImage(tile.image, thumb, stringResource(R.string.chat_image_remove_nth, index + 1)) { onRemove(tile.key) }
            }
        }
    }
}

@Composable
private fun TrayImage(image: ChatImage?, thumb: Dp, removeText: String, onRemove: () -> Unit) {
    Box(
        modifier = Modifier
            .size(thumb)
            .clip(MaterialTheme.shapes.small)
            .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        contentAlignment = Alignment.Center,
    ) {
        if (image == null) {
            val preparing = stringResource(R.string.chat_image_preparing)
            CircularProgressIndicator(
                modifier = Modifier.size(20.dp).semantics { contentDescription = preparing },
                strokeWidth = 3.dp,
            )
        } else {
            Picture(
                image = image,
                side = image.sideFor(DpSize(THUMB, THUMB)),
                decoded = true,
                playing = false,
                contentScale = ContentScale.Crop,
                modifier = Modifier.matchParentSize(),
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .size(48.dp)
                .pressable(removeText, MaterialTheme.shapes.small, onClick = onRemove)
                .padding(4.dp),
            contentAlignment = Alignment.TopEnd,
        ) {
            Box(
                modifier = Modifier.size(22.dp).background(CoroomTheme.colors.overlayStrong, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                CoroomIcon(R.drawable.ic_x, contentDescription = null, tint = MaterialTheme.colorScheme.onSurface, size = 12.dp)
            }
        }
    }
}

private val THUMB = 64.dp
private val SMALL_THUMB = 48.dp
