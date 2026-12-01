package coroom.android.ui.main

import androidx.lifecycle.viewModelScope
import coroom.android.R
import coroom.android.bridge.BridgeException
import coroom.android.bridge.Friend
import coroom.android.bridge.FriendRequest
import coroom.android.bridge.acceptRequest
import coroom.android.bridge.askToJoin
import coroom.android.bridge.declineRequest
import coroom.android.bridge.friends
import coroom.android.bridge.removeFriend
import coroom.android.bridge.requestFriend
import coroom.android.ui.UiText
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

internal fun MainViewModel.updateFriend(id: Long, inRequests: Boolean = false, change: (Friend) -> Friend) {
    _state.update { state ->
        val list = state.friends.list ?: return@update state
        fun requests(requests: List<FriendRequest>) = if (inRequests) {
            requests.map { request ->
                val user = request.user
                if (user != null && user.id == id) request.copy(user = change(user)) else request
            }
        } else {
            requests
        }
        state.copy(
            friends = state.friends.copy(
                list = list.copy(
                    friends = list.friends.map { if (it.id == id) change(it) else it },
                    incoming = requests(list.incoming),
                    outgoing = requests(list.outgoing),
                ),
            ),
        )
    }
}

fun MainViewModel.refreshFriends() {
    if (repository.account.value == null) return
    viewModelScope.launch {
        _state.update { it.copy(friends = it.friends.copy(loading = true)) }
        try {
            val list = repository.friends()
            _state.update { it.copy(friends = FriendsUi(loading = false, list = list)) }
            repository.retryAvatars()
        } catch (error: BridgeException) {
            _state.update { it.copy(friends = it.friends.copy(loading = false, error = error.message)) }
        }
    }
}

fun MainViewModel.askToJoin(friend: Friend) {
    viewModelScope.launch {
        try {
            repository.askToJoin(friend.id)
            askedAt[friend.id] = System.currentTimeMillis()
            _state.update { it.copy(askedToJoin = askedAt.keys.toSet()) }
            _messages.send(UiText.res(R.string.message_asked_to_join, friend.shownName))
            delay(ASK_WINDOW_MS)
            forgetAsk(friend.id)
        } catch (error: BridgeException) {
            _messages.send(UiText.Raw(error.message.orEmpty()))
        }
    }
}

internal fun MainViewModel.forgetAsk(user: Long) {
    askedAt.remove(user)
    _state.update { it.copy(askedToJoin = askedAt.keys.toSet()) }
}

fun MainViewModel.requestFriend(username: String) = friendAction { repository.requestFriend(username.trim().removePrefix("@")) }

fun MainViewModel.acceptRequest(id: Long) = friendAction { repository.acceptRequest(id) }

fun MainViewModel.declineRequest(id: Long) = friendAction { repository.declineRequest(id) }

fun MainViewModel.removeFriend(id: Long) = friendAction { repository.removeFriend(id) }

internal fun MainViewModel.friendAction(action: suspend () -> String) {
    viewModelScope.launch {
        _state.update { it.copy(busy = true) }
        try {
            val text = action()
            if (text.isNotBlank()) _messages.send(UiText.Raw(text))
            refreshFriends()
        } catch (error: BridgeException) {
            _messages.send(UiText.Raw(error.message.orEmpty()))
        } finally {
            _state.update { it.copy(busy = false) }
        }
    }
}

internal const val ASK_WINDOW_MS = 120_000L
