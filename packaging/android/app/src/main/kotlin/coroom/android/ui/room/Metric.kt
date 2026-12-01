package coroom.android.ui.room

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.PillTextField
import coroom.android.ui.components.StatusPill
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.Tone

@Composable
internal fun Metric(label: String, value: String, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    Column(modifier = modifier.padding(horizontal = 12.dp, vertical = 10.dp)) {
        Text(label, style = CoroomText.label, color = colors.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(value, style = CoroomText.metric, color = colors.onSurface, maxLines = 1)
    }
}

@Composable
internal fun PanelSection(title: String) {
    Text(
        text = title,
        style = CoroomText.section,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(top = 10.dp).semantics { heading() },
    )
}

@Composable
internal fun StatRow(label: String, value: String) {
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(label, style = CoroomText.supporting, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
        Text(value, style = CoroomText.figure, color = MaterialTheme.colorScheme.onSurface, textAlign = TextAlign.End)
    }
}

@Composable
internal fun RouteRow(relayed: Boolean?) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            stringResource(R.string.connection_route),
            style = CoroomText.supporting,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.weight(1f),
        )
        StatusPill(
            text = stringResource(
                when (relayed) {
                    true -> R.string.route_relay
                    false -> R.string.route_direct
                    null -> R.string.route_unknown
                },
            ),
            tone = when (relayed) {
                true -> Tone.Warning
                false -> Tone.Success
                null -> Tone.Neutral
            },
        )
    }
}

@Composable
fun ChatPanel(state: RoomUiState, onClose: () -> Unit, onSend: (String) -> Unit) {
    val colors = MaterialTheme.colorScheme
    var draft by rememberSaveable { mutableStateOf("") }
    val listState = rememberLazyListState()
    LaunchedEffect(state.chat.size) {
        if (state.chat.isNotEmpty()) listState.animateScrollToItem(0)
    }
    val send = {
        if (draft.isNotBlank()) {
            onSend(draft)
            draft = ""
        }
    }
    Box(modifier = Modifier.imePadding()) {
        SidePanel(
            title = stringResource(R.string.chat_title),
            width = 340.dp,
            closeDescription = stringResource(R.string.chat_close),
            onClose = onClose,
        ) {
            Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (state.chat.isEmpty()) {
                    Box(modifier = Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                        Text(
                            text = stringResource(R.string.chat_empty),
                            style = CoroomText.supporting,
                            color = colors.onSurfaceVariant,
                            textAlign = TextAlign.Center,
                        )
                    }
                } else {
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        reverseLayout = true,
                        verticalArrangement = Arrangement.spacedBy(10.dp, Alignment.Bottom),
                    ) {
                        items(state.chat.asReversed()) { message ->
                            ChatBubble(message, state.members.firstOrNull { it.guest == message.guest })
                        }
                    }
                }
                state.chatError?.let {
                    Text(it, style = CoroomText.label, color = colors.error)
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    PillTextField(
                        value = draft,
                        onValueChange = { draft = it },
                        placeholder = stringResource(R.string.chat_placeholder),
                        modifier = Modifier.weight(1f),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                        onImeAction = { send() },
                    )
                    FilledIconButton(onClick = send, enabled = draft.isNotBlank()) {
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
    }
}
