package coroom.android.ui.main

import androidx.lifecycle.viewModelScope
import coroom.android.R
import coroom.android.bridge.BridgeException
import coroom.android.bridge.CoroomEvent
import coroom.android.bridge.RoomCode
import coroom.android.bridge.resume
import coroom.android.ui.UiText
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

internal suspend fun MainViewModel.resume() {
    _state.update { it.copy(phase = MainPhase.Resuming) }
    try {
        repository.resume()
    } catch (error: BridgeException) {
        val saved = container.settings.settings.first().hasSavedSession
        val message = error.message.orEmpty()
        val phase = if (!saved || error.code == NOT_SIGNED_IN) MainPhase.SignedOut() else MainPhase.ResumeFailed(message)
        _state.update { it.copy(phase = phase) }
    }
}

fun MainViewModel.retryResume() {
    viewModelScope.launch { resume() }
}

fun MainViewModel.signInAgain() {
    _state.update { it.copy(phase = MainPhase.SignedOut()) }
}

internal suspend fun MainViewModel.onEvent(event: CoroomEvent) {
    when (event) {
        is CoroomEvent.Presence -> updateFriend(event.user) {
            it.copy(online = event.online, activity = if (event.online) it.activity else null)
        }
        is CoroomEvent.ActivityChanged -> updateFriend(event.user) { it.copy(activity = event.activity) }
        is CoroomEvent.AvatarChanged -> updateFriend(event.user, inRequests = true) { it.copy(avatar = event.avatar) }
        is CoroomEvent.FriendRequested -> {
            refreshFriends()
            _messages.send(UiText.res(R.string.message_friend_requested, event.fromName))
        }
        is CoroomEvent.JoinDeclined -> {
            forgetAsk(event.fromUser)
            _messages.send(UiText.res(R.string.message_join_declined, event.fromName))
        }
        is CoroomEvent.JoinRequestFailed -> _messages.send(
            event.message?.let { UiText.Raw(it) } ?: UiText.res(R.string.message_join_request_offline),
        )
        is CoroomEvent.Invited -> {
            val asked = askedAt[event.fromUser]
            if (asked != null && System.currentTimeMillis() - asked < ASK_WINDOW_MS) {
                forgetAsk(event.fromUser)
                join(event.code, event.fromName)
            }
        }
        else -> Unit
    }
}

fun MainViewModel.join(code: String, hostName: String? = null) {
    val clean = RoomCode.clean(code)
    if (!RoomCode.isValid(clean)) {
        _state.update { it.copy(joinFailure = JoinFailure(clean, UiText.res(R.string.message_invalid_code))) }
        return
    }
    _state.update { it.copy(joinFailure = null) }
    val state = _state.value
    val account = state.account
    val hostUser: Long? = state.invitations.firstOrNull { RoomCode.clean(it.code) == clean }?.fromUser
        ?: account?.userId?.takeIf { state.ownRooms.any { room -> RoomCode.clean(room.code) == clean } }
    val hostAvatar: Long? = when {
        hostUser == null -> null
        hostUser == account?.userId -> account.avatar
        else -> state.friends.list?.friends?.firstOrNull { it.id == hostUser }?.avatar
    }
    val request = RoomRequest(clean, hostName, hostUser, hostAvatar)
    if (_state.value.phase == MainPhase.SignedIn) _rooms.trySend(request) else pendingJoin = request
}

internal fun MainViewModel.updateCall(action: suspend () -> Unit) {
    viewModelScope.launch {
        try {
            action()
        } catch (error: BridgeException) {
            _messages.send(UiText.Raw(error.message.orEmpty()))
        }
    }
}

private const val NOT_SIGNED_IN = "not_signed_in"

fun MainViewModel.joinFailed(code: String, error: String) {
    _state.update { it.copy(joinFailure = JoinFailure(RoomCode.clean(code), UiText.Raw(error))) }
}
