package coroom.android.ui.room

import android.text.format.DateFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.ChatImage
import coroom.android.bridge.ChatMessage
import coroom.android.bridge.Member
import coroom.android.ui.components.Avatar
import coroom.android.ui.theme.CoroomText
import java.util.Date

@Composable
internal fun ChatBubble(message: ChatMessage, author: Member?, picture: @Composable (ChatImage) -> Unit) {
    val colors = MaterialTheme.colorScheme
    val ink = if (message.own) colors.onPrimaryContainer else colors.onSurface
    val quiet = if (message.own) colors.onPrimaryContainer else colors.onSurfaceVariant
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = if (message.own) SEAT + SEAT_GAP else 0.dp),
        horizontalArrangement = Arrangement.spacedBy(SEAT_GAP, if (message.own) Alignment.End else Alignment.Start),
    ) {
        if (!message.own) ChatSeat(message, author)
        Column(
            modifier = Modifier
                .clip(if (message.own) OwnBubble else OtherBubble)
                .background(if (message.own) colors.primaryContainer else colors.surfaceContainerHighest)
                .semantics(mergeDescendants = true) { }
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            BubbleHead(message, ink, quiet)
            if (message.text.isNotEmpty()) Text(text = message.text, style = CoroomText.supporting, color = ink)
            message.image?.let { picture(it) }
        }
    }
}

@Composable
internal fun ChatSeat(message: ChatMessage, author: Member?) {
    Avatar(
        name = message.name,
        seed = author?.user ?: message.name.hashCode().toLong(),
        size = SEAT,
        user = author?.user,
        avatar = author?.avatar,
    )
}

@Composable
private fun BubbleHead(message: ChatMessage, ink: Color, quiet: Color) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = message.shownName(),
            style = CoroomText.author,
            color = ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        if (message.guest == 0 && !message.own) {
            Text(text = stringResource(R.string.seat_host), style = CoroomText.label, color = quiet, maxLines = 1)
        }
        Text(text = clock(message.atUnixMs), style = CoroomText.label, color = quiet, maxLines = 1)
    }
}

@Composable
internal fun ChatMessage.shownName(): String = if (own) stringResource(R.string.seat_you) else name

@Composable
internal fun clock(atUnixMs: Long): String {
    val context = LocalContext.current
    return remember(context, atUnixMs) { DateFormat.getTimeFormat(context).format(Date(atUnixMs)) }
}

private val SEAT = 28.dp

private val SEAT_GAP = 10.dp

private val OwnBubble = RoundedCornerShape(topStart = 14.dp, topEnd = 4.dp, bottomEnd = 14.dp, bottomStart = 14.dp)

private val OtherBubble = RoundedCornerShape(topStart = 4.dp, topEnd = 14.dp, bottomEnd = 14.dp, bottomStart = 14.dp)
