package coroom.android.ui.room

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.ChatMessage
import coroom.android.bridge.Member
import coroom.android.ui.components.Avatar
import coroom.android.ui.theme.CoroomText

@Composable
internal fun ChatBubble(message: ChatMessage, author: Member?) {
    val colors = MaterialTheme.colorScheme
    if (message.own) {
        Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
            Text(
                text = message.text,
                style = CoroomText.supporting,
                color = colors.onPrimaryContainer,
                modifier = Modifier
                    .widthIn(max = 240.dp)
                    .clip(OwnBubble)
                    .background(colors.primaryContainer)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            )
        }
    } else {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Top) {
            Avatar(
                name = message.name,
                seed = author?.user ?: message.name.hashCode().toLong(),
                size = 28.dp,
                user = author?.user,
                avatar = author?.avatar,
            )
            Column {
                Text(
                    text = if (message.guest == 0) stringResource(R.string.chat_host_name, message.name) else message.name,
                    style = CoroomText.label,
                    color = colors.onSurfaceVariant,
                )
                Text(
                    text = message.text,
                    style = CoroomText.supporting,
                    color = colors.onSurface,
                    modifier = Modifier
                        .padding(top = 2.dp)
                        .clip(OtherBubble)
                        .background(colors.surfaceContainerHighest)
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                )
            }
        }
    }
}

private val OwnBubble = RoundedCornerShape(topStart = 14.dp, topEnd = 4.dp, bottomEnd = 14.dp, bottomStart = 14.dp)

private val OtherBubble = RoundedCornerShape(topStart = 4.dp, topEnd = 14.dp, bottomEnd = 14.dp, bottomStart = 14.dp)
