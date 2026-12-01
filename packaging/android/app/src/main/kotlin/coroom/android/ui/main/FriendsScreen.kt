package coroom.android.ui.main

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.Friend
import coroom.android.bridge.FriendActivity
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.LabeledField
import coroom.android.ui.components.Notice
import coroom.android.ui.components.TonalButton
import coroom.android.ui.theme.CoroomText

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FriendsScreen(
    state: MainUiState,
    contentPadding: PaddingValues,
    onRefresh: () -> Unit,
    onAskToJoin: (Friend) -> Unit,
    onAccept: (Long) -> Unit,
    onDecline: (Long) -> Unit,
    onRemove: (Long) -> Unit,
    onAdd: (String) -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    var searching by rememberSaveable { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    var adding by rememberSaveable { mutableStateOf(false) }
    var removing by remember { mutableStateOf<Friend?>(null) }

    val list = state.friends.list
    val matches: (String, String) -> Boolean = { name, user ->
        query.isBlank() || name.contains(query.trim(), ignoreCase = true) || user.contains(query.trim(), ignoreCase = true)
    }
    val friends = list?.friends.orEmpty().filter { matches(it.shownName, it.username) }
    val online = friends.filter { it.online }
        .sortedWith(compareBy<Friend> { it.activityKind != FriendActivity.Hosting }.thenBy { it.shownName.lowercase() })
    val offline = friends.filterNot { it.online }.sortedBy { it.shownName.lowercase() }
    val incoming = list?.incoming.orEmpty()
    val outgoing = list?.outgoing.orEmpty()

    Box(modifier = Modifier.fillMaxSize().padding(contentPadding)) {
        PullToRefreshBox(
            isRefreshing = state.friends.loading && list != null,
            onRefresh = onRefresh,
            modifier = Modifier.fillMaxSize(),
        ) {
            Column(
                modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Column(modifier = Modifier.widthIn(max = CONTENT_MAX_WIDTH).fillMaxWidth()) {
                    Row(
                        modifier = Modifier.padding(start = 20.dp, end = 8.dp, top = 12.dp, bottom = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = stringResource(R.string.friends_title),
                            style = CoroomText.screenTitle,
                            color = colors.onSurface,
                            modifier = Modifier.weight(1f),
                        )
                        IconButton(onClick = {
                            searching = !searching
                            if (!searching) query = ""
                        }) {
                            CoroomIcon(
                                if (searching) R.drawable.ic_x else R.drawable.ic_search,
                                contentDescription = stringResource(if (searching) R.string.friends_search_close else R.string.friends_search),
                            )
                        }
                    }

                    Column(
                        modifier = Modifier
                            .padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 96.dp)
                            .animateContentSize(),
                        verticalArrangement = Arrangement.spacedBy(20.dp),
                    ) {
                        AnimatedVisibility(visible = searching) {
                            LabeledField(
                                label = stringResource(R.string.friends_search_label),
                                value = query,
                                onValueChange = { query = it },
                                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                            )
                        }

                        when {
                            list == null && state.friends.error != null -> Notice(
                                title = stringResource(R.string.friends_error_title),
                                body = state.friends.error,
                                icon = R.drawable.ic_triangle_alert,
                                actions = { TonalButton(stringResource(R.string.action_retry), onRefresh) },
                            )
                            list == null -> Text(
                                text = stringResource(R.string.friends_loading),
                                style = CoroomText.supporting,
                                color = colors.onSurfaceVariant,
                                modifier = Modifier.padding(horizontal = 4.dp),
                            )
                            list.friends.isEmpty() && incoming.isEmpty() && outgoing.isEmpty() -> Notice(
                                title = stringResource(R.string.friends_empty_title),
                                body = stringResource(R.string.friends_empty_body),
                                icon = R.drawable.ic_users,
                            )
                            else -> {
                                if (incoming.isNotEmpty()) Requests(incoming, state.busy, onAccept, onDecline)
                                FriendGroups(online, offline, state.askedToJoin, onAskToJoin) { removing = it }
                                if (outgoing.isNotEmpty()) Outgoing(outgoing, state.busy, onDecline)
                                if (friends.isEmpty() && query.isNotBlank()) {
                                    Text(
                                        text = stringResource(R.string.friends_search_empty, query.trim()),
                                        style = CoroomText.supporting,
                                        color = colors.onSurfaceVariant,
                                        modifier = Modifier.padding(horizontal = 4.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        ExtendedFloatingActionButton(
            onClick = { adding = true },
            modifier = Modifier.align(Alignment.BottomEnd).padding(16.dp),
            icon = { CoroomIcon(R.drawable.ic_user_plus, contentDescription = null, tint = LocalContentColor.current) },
            text = { Text(stringResource(R.string.friends_add)) },
        )
    }

    if (adding) {
        AddFriendDialog(
            onDismiss = { adding = false },
            onAdd = {
                adding = false
                onAdd(it)
            },
        )
    }
    removing?.let { friend ->
        RemoveFriendDialog(
            friend = friend,
            onDismiss = { removing = null },
            onConfirm = {
                removing = null
                onRemove(friend.id)
            },
        )
    }
}
