package coroom.android

import coroom.android.bridge.lobbyStart
import coroom.android.bridge.lobbyStop
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

internal fun AppContainer.manageLobby() {
    scope.launch {
        combine(
            repository.account,
            repository.inRoom,
            _foreground,
            settings.settings.map { it.notifyInvitations }.distinctUntilChanged(),
        ) { account, inRoom, foreground, notify ->
            when {
                account == null || inRoom -> LobbyWish.Closed
                foreground || notify -> LobbyWish.Open
                else -> LobbyWish.CloseSoon
            }
        }.distinctUntilChanged().collectLatest { wish ->
            when (wish) {
                LobbyWish.Open -> runCatching { repository.lobbyStart() }
                LobbyWish.Closed -> repository.lobbyStop()
                LobbyWish.CloseSoon -> {
                    delay(BACKGROUND_LOBBY_MS)
                    repository.lobbyStop()
                }
            }
        }
    }
}

private enum class LobbyWish { Open, Closed, CloseSoon }

private const val BACKGROUND_LOBBY_MS = 60_000L
