package coroom.android.bridge

import coroom.android.Native
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlin.concurrent.thread

internal fun CoroomRepository.startEventLoop() {
    thread(name = "coroom-events", isDaemon = true) {
        while (true) {
            val text = try {
                Native.nextEvent(EVENT_WAIT_MS)
            } catch (_: Throwable) {
                null
            } ?: continue
            val event = parseEvent(text, sentences) ?: continue
            remember(event)
            if (!_events.tryEmit(event)) {
                runBlocking { _events.emit(event) }
            }
        }
    }
}

internal fun CoroomRepository.remember(event: CoroomEvent) {
    when (event) {
        is CoroomEvent.ServerStatus -> {
            val cameBack = event.online && _serverStatus.value?.online != true
            _serverStatus.value = event
            if (cameBack) retryAvatars()
            if (event.online) _protocolMismatch.value = null
        }
        is CoroomEvent.Update -> _update.value = event.state
        is CoroomEvent.UpdateInstall -> _pendingInstall.value = event.path
        is CoroomEvent.ProtocolMismatch -> _protocolMismatch.value = event
        is CoroomEvent.Members -> retryAvatars()
        is CoroomEvent.OwnRooms -> _ownRooms.value = event.rooms
        is CoroomEvent.AvatarChanged -> _account.update { account ->
            if (account != null && account.userId == event.user) account.copy(avatar = event.avatar) else account
        }
        is CoroomEvent.Invited -> {
            val now = System.currentTimeMillis()
            _invitations.update { list ->
                val fresh = list.filter { it.code != event.code && now - it.receivedAtMs < INVITATION_TTL_MS }
                (listOf(Invitation(event.fromUser, event.fromName, event.code, now)) + fresh)
                    .take(MAX_INVITATIONS)
            }
            scope.launch {
                delay(INVITATION_TTL_MS)
                _invitations.update { list -> list.filterNot { it.code == event.code && it.receivedAtMs == now } }
            }
        }
        else -> Unit
    }
}

private const val EVENT_WAIT_MS = 1_000L
private const val MAX_INVITATIONS = 5
private const val INVITATION_TTL_MS = 60_000L
