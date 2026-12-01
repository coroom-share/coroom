package coroom.android.ui.main

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.Account
import coroom.android.bridge.Friend
import coroom.android.bridge.RoomCode
import coroom.android.ui.components.Avatar
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.Lamp
import coroom.android.ui.components.serverDotColor
import coroom.android.ui.text
import coroom.android.ui.theme.CoroomText

@Composable
fun HomeScreen(
    state: MainUiState,
    contentPadding: PaddingValues,
    onJoin: (code: String, hostName: String?) -> Unit,
    onAskToJoin: (Friend) -> Unit,
    onOpenAccount: () -> Unit,
    onOpenFriends: () -> Unit,
    updates: UpdateActions = UpdateActions.None,
    onOpenDiagnostics: () -> Unit = {},
) {
    val account = state.account ?: return
    var code by rememberSaveable { mutableStateOf("") }
    val failure = state.joinFailure
    LaunchedEffect(failure) { if (failure != null) code = failure.code }
    val joinError = failure?.takeIf { it.code == code }?.message?.text()
    val diagnostics = onOpenDiagnostics.takeIf { state.readiness.pending }

    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        val twoPane = maxWidth >= TWO_PANE_MIN_WIDTH
        val roomsWidth = if (twoPane) (maxWidth - PAGE_MARGIN * 2 - PANE_GAP) / 2 else maxWidth - PAGE_MARGIN * 2
        val stackJoin = roomsWidth < JOIN_ROW_MIN_WIDTH
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(contentPadding)
                .padding(start = PAGE_MARGIN, end = PAGE_MARGIN, bottom = 24.dp),
        ) {
            HomeTopBar(account, onOpenAccount)
            Greeting(account, state.serverOnline)
            Spacer(Modifier.height(24.dp))
            if (twoPane) {
                Row(horizontalArrangement = Arrangement.spacedBy(PANE_GAP)) {
                    HomeRooms(
                        state = state,
                        account = account,
                        code = code,
                        onCode = { code = RoomCode.clean(it) },
                        onJoin = onJoin,
                        updates = updates,
                        stackJoin = stackJoin,
                        modifier = Modifier.weight(1f),
                        joinError = joinError,
                        onOpenDiagnostics = diagnostics,
                    )
                    HomeFriends(state, onAskToJoin, onOpenFriends, modifier = Modifier.weight(1f))
                }
            } else {
                HomeRooms(
                    state = state,
                    account = account,
                    code = code,
                    onCode = { code = RoomCode.clean(it) },
                    onJoin = onJoin,
                    updates = updates,
                    stackJoin = stackJoin,
                    modifier = Modifier.fillMaxWidth(),
                    joinError = joinError,
                    onOpenDiagnostics = diagnostics,
                )
                Spacer(Modifier.height(28.dp))
                HomeFriends(state, onAskToJoin, onOpenFriends, modifier = Modifier.fillMaxWidth())
            }
        }
    }
}

@Composable
private fun HomeTopBar(account: Account, onOpenAccount: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        CoroomIcon(R.drawable.ic_radio, contentDescription = null, tint = colors.primary, size = 26.dp)
        Text(
            text = stringResource(R.string.app_name),
            style = CoroomText.wordmark,
            color = colors.onSurface,
            modifier = Modifier.weight(1f),
        )
        val accountLabel = stringResource(R.string.home_account_button, account.shownName)
        Box(
            modifier = Modifier
                .size(48.dp)
                .clip(MaterialTheme.shapes.medium)
                .clickable(role = Role.Button, onClick = onOpenAccount)
                .semantics { contentDescription = accountLabel },
            contentAlignment = Alignment.Center,
        ) {
            Avatar(name = account.shownName, seed = account.userId, user = account.userId, avatar = account.avatar)
        }
    }
}

@Composable
private fun Greeting(account: Account, online: Boolean?) {
    val colors = MaterialTheme.colorScheme
    Column(modifier = Modifier.padding(horizontal = 4.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(
            text = stringResource(R.string.home_greeting, account.shownName),
            style = CoroomText.greeting,
            color = colors.onSurface,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Lamp(serverDotColor(online))
            Text(
                text = stringResource(
                    when (online) {
                        true -> R.string.home_server_online
                        false -> R.string.home_server_offline
                        null -> R.string.home_server_connecting
                    },
                    account.serverHost,
                ),
                style = CoroomText.supporting,
                color = colors.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun HomeRooms(
    state: MainUiState,
    account: Account,
    code: String,
    onCode: (String) -> Unit,
    onJoin: (code: String, hostName: String?) -> Unit,
    updates: UpdateActions,
    stackJoin: Boolean,
    modifier: Modifier = Modifier,
    joinError: String? = null,
    onOpenDiagnostics: (() -> Unit)? = null,
) {
    Column(modifier = modifier.animateContentSize(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        val mismatch = state.protocolMismatch
        mismatch?.let { ProtocolBanner(it.host, it.gap, state.update, updates) }
        if (mismatch?.gap?.clientOlder != true || state.update?.stage == "failed") {
            UpdateBanner(state.update, updates)
        }
        JoinCard(
            code = code,
            onCode = onCode,
            onJoin = { onJoin(code, null) },
            stacked = stackJoin,
            error = joinError,
            onOpenDiagnostics = onOpenDiagnostics,
        )
        if (state.ownRooms.isNotEmpty()) OwnRooms(state.ownRooms, account, onJoin)
        Invitations(state.invitations, state.friends.list?.friends.orEmpty(), state.nowMs, onJoin)
    }
}
