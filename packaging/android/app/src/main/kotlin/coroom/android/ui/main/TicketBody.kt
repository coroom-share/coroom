package coroom.android.ui.main

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.Friend
import coroom.android.bridge.FriendActivity
import coroom.android.platform.Gamepad
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.ListCard
import coroom.android.ui.components.Notice
import coroom.android.ui.components.PersonRow
import coroom.android.ui.components.RowDivider
import coroom.android.ui.components.SeatOccupant
import coroom.android.ui.components.SeatRow
import coroom.android.ui.components.SectionHeader
import coroom.android.ui.components.SignageCode
import coroom.android.ui.components.TonalButton
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun TicketBody(
    host: SeatOccupant,
    title: String,
    code: String,
    lampRing: Color,
    modifier: Modifier = Modifier,
    detail: @Composable RowScope.() -> Unit,
) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            SeatRow(
                occupants = listOf(host),
                seatSize = 40.dp,
                ownSeat = true,
                showLabels = false,
                lampRing = lampRing,
            )
            Text(
                text = title,
                style = CoroomText.itemTitle,
                modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SignageCode(code, modifier = Modifier.padding(end = 2.dp))
            detail()
        }
    }
}

@Composable
internal fun HomeFriends(
    state: MainUiState,
    onAskToJoin: (Friend) -> Unit,
    onOpenFriends: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val all = state.friends.list?.friends.orEmpty()
    val online = all.filter { it.online }
        .sortedWith(compareBy<Friend> { it.activityKind != FriendActivity.Hosting }.thenBy { it.shownName.lowercase() })
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionHeader(stringResource(R.string.home_friends_online))
        when {
            state.serverOnline == false -> Notice(
                title = stringResource(R.string.home_offline_title),
                body = stringResource(R.string.home_offline_body),
                icon = R.drawable.ic_wifi_off,
            )
            state.friends.list == null && state.friends.error != null -> Notice(
                title = stringResource(R.string.friends_error_title),
                body = state.friends.error,
                icon = R.drawable.ic_triangle_alert,
            )
            state.friends.list == null -> Text(
                text = stringResource(R.string.friends_loading),
                style = CoroomText.supporting,
                color = colors.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
            all.isEmpty() -> Notice(
                title = stringResource(R.string.friends_empty_title),
                body = stringResource(R.string.home_friends_none_body),
                icon = R.drawable.ic_user_plus,
                actions = {
                    TonalButton(text = stringResource(R.string.friends_add), onClick = onOpenFriends)
                },
            )
            online.isEmpty() -> Text(
                text = stringResource(R.string.home_friends_online_empty),
                style = CoroomText.supporting,
                color = colors.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
            else -> ListCard {
                online.forEachIndexed { index, friend ->
                    if (index > 0) RowDivider()
                    FriendRow(friend, asked = friend.id in state.askedToJoin, onAskToJoin = onAskToJoin)
                }
            }
        }
        state.pads.firstOrNull()?.let { PadHint(it) }
    }
}

@Composable
fun FriendRow(
    friend: Friend,
    asked: Boolean,
    onAskToJoin: (Friend) -> Unit,
    trailing: @Composable () -> Unit = {},
) {
    val hosting = friend.activityKind == FriendActivity.Hosting
    PersonRow(
        name = friend.shownName,
        seed = friend.id,
        supporting = friendStatus(friend),
        offline = !friend.online,
        user = friend.id,
        avatar = friend.avatar,
        lamp = if (friend.online) CoroomTheme.colors.successDot else null,
        supportingLamp = if (hosting) CoroomTheme.colors.live else null,
    ) {
        if (hosting) {
            TonalButton(
                text = stringResource(if (asked) R.string.friends_asked else R.string.friends_ask_to_join),
                onClick = { onAskToJoin(friend) },
                enabled = !asked,
            )
        } else {
            trailing()
        }
    }
}

@Composable
fun friendStatus(friend: Friend): String = stringResource(
    when {
        !friend.online -> R.string.friend_offline
        friend.activityKind == FriendActivity.Hosting -> R.string.friend_hosting
        friend.activityKind == FriendActivity.Playing -> R.string.friend_playing
        else -> R.string.friend_online
    },
)

@Composable
private fun PadHint(pad: Gamepad) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        CoroomIcon(R.drawable.ic_gamepad_2, contentDescription = null, size = 20.dp)
        Text(
            text = stringResource(
                if (pad.canVibrate) R.string.home_pad_hint else R.string.home_pad_hint_no_rumble,
                pad.name,
            ),
            style = CoroomText.supporting,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

internal val FIELD_LABEL_INSET = 8.dp

internal val TWO_PANE_MIN_WIDTH = 900.dp

internal val PAGE_MARGIN = 16.dp
