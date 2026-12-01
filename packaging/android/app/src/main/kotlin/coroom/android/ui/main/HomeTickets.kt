package coroom.android.ui.main

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.Account
import coroom.android.bridge.Friend
import coroom.android.bridge.Invitation
import coroom.android.bridge.OwnRoom
import coroom.android.ui.components.Lamp
import coroom.android.ui.components.SeatOccupant
import coroom.android.ui.components.SectionHeader
import coroom.android.ui.components.Ticket
import coroom.android.ui.components.relativeTime
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun OwnRooms(rooms: List<OwnRoom>, account: Account, onJoin: (code: String, hostName: String?) -> Unit) {
    val colors = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        rooms.forEach { room ->
            Ticket(
                stubLabel = stringResource(R.string.action_join),
                onStub = { onJoin(room.code, account.shownName) },
                stubDescription = stringResource(R.string.ticket_join_own, room.device),
                containerColor = colors.secondaryContainer,
                contentColor = colors.onSecondaryContainer,
            ) {
                TicketBody(
                    host = SeatOccupant(
                        name = account.shownName,
                        seed = account.userId,
                        user = account.userId,
                        avatar = account.avatar,
                    ),
                    title = stringResource(R.string.home_own_room_title, room.device),
                    code = room.code,
                    lampRing = colors.secondaryContainer,
                    modifier = Modifier.weight(1f),
                ) {
                    Lamp(CoroomTheme.colors.live)
                    Text(
                        text = stringResource(R.string.room_live),
                        style = CoroomText.pill,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

@Composable
internal fun Invitations(
    invitations: List<Invitation>,
    friends: List<Friend>,
    nowMs: Long,
    onJoin: (code: String, hostName: String?) -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionHeader(stringResource(R.string.home_invitations), modifier = Modifier.padding(top = 8.dp))
        if (invitations.isEmpty()) {
            Text(
                text = stringResource(R.string.home_invitations_empty),
                style = CoroomText.supporting,
                color = colors.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
        }
        invitations.forEach { invitation ->
            val friend = friends.firstOrNull { it.id == invitation.fromUser }
            Ticket(
                stubLabel = stringResource(R.string.action_join),
                onStub = { onJoin(invitation.code, invitation.fromName) },
                stubDescription = stringResource(R.string.ticket_join_invitation, invitation.fromName),
            ) {
                TicketBody(
                    host = SeatOccupant(
                        name = invitation.fromName,
                        seed = invitation.fromUser,
                        user = invitation.fromUser,
                        avatar = friend?.avatar,
                        lamp = if (friend?.online == true) CoroomTheme.colors.successDot else null,
                    ),
                    title = stringResource(R.string.home_invitation_title, invitation.fromName),
                    code = invitation.code,
                    lampRing = colors.primaryContainer,
                    modifier = Modifier.weight(1f),
                ) {
                    Text(
                        text = relativeTime(invitation.receivedAtMs, nowMs),
                        style = CoroomText.label,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}
