package coroom.android.ui.main

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.Friend
import coroom.android.bridge.FriendRequest
import coroom.android.ui.components.Avatar
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.ListCard
import coroom.android.ui.components.PersonRow
import coroom.android.ui.components.RowDivider
import coroom.android.ui.components.SecondaryButton
import coroom.android.ui.components.SectionHeader
import coroom.android.ui.components.TonalButton
import coroom.android.ui.theme.CoroomText

@Composable
internal fun FriendGroups(
    online: List<Friend>,
    offline: List<Friend>,
    asked: Set<Long>,
    onAskToJoin: (Friend) -> Unit,
    onRemove: (Friend) -> Unit,
) {
    if (online.isNotEmpty()) {
        FriendGroup(stringResource(R.string.friends_online_count, online.size)) {
            online.forEachIndexed { index, friend ->
                if (index > 0) RowDivider()
                FriendRow(friend, asked = friend.id in asked, onAskToJoin = onAskToJoin) {
                    FriendMenu(friend, onRemove)
                }
            }
        }
    }
    if (offline.isNotEmpty()) {
        FriendGroup(stringResource(R.string.friends_offline_count, offline.size)) {
            offline.forEachIndexed { index, friend ->
                if (index > 0) RowDivider()
                FriendRow(friend, asked = false, onAskToJoin = onAskToJoin) {
                    FriendMenu(friend, onRemove)
                }
            }
        }
    }
}

@Composable
internal fun RemoveFriendDialog(friend: Friend, onDismiss: () -> Unit, onConfirm: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.friends_remove_title, friend.shownName)) },
        text = { Text(stringResource(R.string.friends_remove_body)) },
        confirmButton = {
            TextButton(onClick = onConfirm) {
                Text(stringResource(R.string.friends_remove_confirm), color = MaterialTheme.colorScheme.error)
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) } },
    )
}

@Composable
private fun FriendGroup(title: String, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionHeader(title)
        ListCard { content() }
    }
}

@Composable
private fun FriendMenu(friend: Friend, onRemove: (Friend) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }) {
            CoroomIcon(
                R.drawable.ic_ellipsis_vertical,
                contentDescription = stringResource(R.string.friends_more, friend.shownName),
                size = 20.dp,
            )
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(
                text = { Text(stringResource(R.string.friends_remove)) },
                onClick = {
                    open = false
                    onRemove(friend)
                },
            )
        }
    }
}

@Composable
internal fun Requests(
    requests: List<FriendRequest>,
    busy: Boolean,
    onAccept: (Long) -> Unit,
    onDecline: (Long) -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    FriendGroup(stringResource(R.string.friends_requests)) {
        requests.forEachIndexed { index, request ->
            if (index > 0) RowDivider()
            Column(
                modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 12.dp, top = 12.dp, bottom = 8.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Avatar(
                        name = request.shownName,
                        seed = request.user?.id ?: request.id,
                        user = request.user?.id,
                        avatar = request.user?.avatar,
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(request.shownName, style = CoroomText.itemTitle, color = colors.onSurface)
                        Text(
                            stringResource(R.string.friends_request_incoming, request.username),
                            style = CoroomText.supporting,
                            color = colors.onSurfaceVariant,
                        )
                    }
                }
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                    SecondaryButton(stringResource(R.string.friends_decline), { onDecline(request.id) }, enabled = !busy)
                    TonalButton(stringResource(R.string.friends_accept), { onAccept(request.id) }, enabled = !busy)
                }
            }
        }
    }
}

@Composable
internal fun Outgoing(requests: List<FriendRequest>, busy: Boolean, onCancel: (Long) -> Unit) {
    FriendGroup(stringResource(R.string.friends_outgoing)) {
        requests.forEachIndexed { index, request ->
            if (index > 0) RowDivider()
            PersonRow(
                name = request.shownName,
                seed = request.user?.id ?: request.id,
                supporting = stringResource(R.string.friends_request_outgoing, request.username),
                user = request.user?.id,
                avatar = request.user?.avatar,
            ) {
                SecondaryButton(stringResource(R.string.action_cancel), { onCancel(request.id) }, enabled = !busy)
            }
        }
    }
}
