package coroom.android.ui.room

import android.animation.ValueAnimator
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.ChatMessage
import coroom.android.bridge.OutgoingImage
import coroom.android.ui.theme.CoroomText

class ChatActions(
    val draft: MutableState<String>,
    val onSend: () -> Unit,
    val onAttach: () -> Unit,
    val onRemove: (Long) -> Unit,
    val onRetry: (Long) -> Unit,
    val onFetch: (String) -> Unit,
    val onView: (String?) -> Unit,
    val onSave: (ShownImage) -> Unit,
)

@Composable
fun ChatPanel(state: RoomUiState, actions: ChatActions, onClose: () -> Unit) {
    val tray = state.tray
    BoxWithConstraints(modifier = Modifier.imePadding()) {
        val cramped = tray.isNotEmpty() && maxHeight < HEADED_HEIGHT
        SidePanel(
            title = stringResource(R.string.chat_title),
            width = 340.dp,
            closeDescription = stringResource(R.string.chat_close),
            onClose = onClose,
            headed = !cramped,
        ) {
            Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Conversation(state, actions, Modifier.weight(1f).fillMaxWidth())
                    state.chatError?.let {
                        Text(
                            text = it,
                            style = CoroomText.label,
                            color = MaterialTheme.colorScheme.error,
                            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        )
                    }
                }
                ChatComposer(tray, cramped, actions)
            }
        }
    }
}

@Composable
private fun Conversation(state: RoomUiState, actions: ChatActions, modifier: Modifier) {
    val listState = rememberLazyListState()
    val rows = remember(state.chat, state.outbox, state.failedAfter) { state.newestFirst }
    val playing = state.viewing == null && ValueAnimator.areAnimatorsEnabled()
    if (rows.isEmpty()) {
        Box(modifier = modifier, contentAlignment = Alignment.Center) {
            Text(
                text = stringResource(R.string.chat_empty),
                style = CoroomText.supporting,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        }
        return
    }
    LaunchedEffect(rows.first().key) { listState.animateScrollToItem(0) }
    LazyColumn(
        state = listState,
        modifier = modifier,
        reverseLayout = true,
        verticalArrangement = Arrangement.spacedBy(10.dp, Alignment.Bottom),
    ) {
        items(rows, key = { it.key }) { row ->
            when (row) {
                is ChatRow.Said -> ChatBubble(row.message, state.members.firstOrNull { it.guest == row.message.guest }) {
                    MessagePicture(row.message, it, state.progressOf(it), playing, actions)
                }
                is ChatRow.Leaving -> ChatBubble(row.out.message(), author = null) {
                    LeavingPicture(row.out, state.progressOf(it), actions)
                }
            }
        }
    }
}

private fun OutgoingImage.message() = ChatMessage(text = text, atUnixMs = atUnixMs, own = true, image = image)

private val HEADED_HEIGHT = 260.dp
