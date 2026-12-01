package coroom.android.ui.main

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import coroom.android.AppContainer
import coroom.android.R
import coroom.android.Startup
import coroom.android.bridge.installFailed
import coroom.android.bridge.installHandled
import coroom.android.bridge.updateCheck
import coroom.android.bridge.updateInstall
import coroom.android.bridge.updateNow
import coroom.android.bridge.updateRetry
import coroom.android.bridge.updateSetAuto
import coroom.android.bridge.updateSetCheck
import coroom.android.ui.UiText
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

class MainViewModel(internal val container: AppContainer) : ViewModel() {
    internal val repository = container.repository
    internal val _state = MutableStateFlow(MainUiState())
    val state: StateFlow<MainUiState> = _state.asStateFlow()

    internal val _messages = Channel<UiText>(Channel.BUFFERED)

    val messages: Flow<UiText> = _messages.receiveAsFlow()

    internal val _rooms = Channel<RoomRequest>(Channel.BUFFERED)

    val rooms: Flow<RoomRequest> = _rooms.receiveAsFlow()

    internal val _logShares = Channel<List<String>>(Channel.BUFFERED)

    val logShares: Flow<List<String>> = _logShares.receiveAsFlow()

    internal var pendingJoin: RoomRequest? = null
    internal val askedAt = mutableMapOf<Long, Long>()

    init {
        viewModelScope.launch {
            container.startup.collect { startup ->
                when (startup) {
                    Startup.Starting -> Unit
                    is Startup.Failed -> _state.update { it.copy(phase = MainPhase.Failed(startup.message)) }
                    is Startup.Ready -> if (startup.sessionLost) {
                        _state.update { it.copy(phase = MainPhase.SignedOut(sessionLost = true)) }
                    } else if (repository.account.value == null) {
                        resume()
                    }
                }
            }
        }
        viewModelScope.launch {
            repository.account.collect { account ->
                _state.update { state ->
                    val phase = when {
                        account != null -> MainPhase.SignedIn
                        state.phase == MainPhase.SignedIn -> MainPhase.SignedOut()
                        else -> state.phase
                    }
                    state.copy(account = account, phase = phase)
                }
                if (account != null) {
                    container.settings.setHasSavedSession(true)
                    refreshFriends()
                    checkReadiness()
                    pendingJoin?.let {
                        pendingJoin = null
                        _rooms.send(it)
                    }
                }
            }
        }
        viewModelScope.launch {
            repository.serverStatus.collect { status ->
                val wasOffline = _state.value.serverOnline != true
                _state.update { it.copy(serverOnline = status?.online) }
                if (status?.online == true && wasOffline && _state.value.friends.error != null) refreshFriends()
            }
        }
        viewModelScope.launch {
            repository.invitations.collect { list ->
                _state.update { it.copy(invitations = list, nowMs = System.currentTimeMillis()) }
            }
        }
        viewModelScope.launch {
            repository.ownRooms.collect { rooms -> _state.update { it.copy(ownRooms = rooms) } }
        }
        viewModelScope.launch {
            container.gamepads.pads.collect { pads ->
                _state.update { it.copy(pads = pads) }
                refreshBridgePads()
                checkReadiness()
            }
        }
        viewModelScope.launch {
            container.settings.settings.collect { settings -> _state.update { it.copy(settings = settings) } }
        }
        viewModelScope.launch { repository.events.collect(::onEvent) }
        viewModelScope.launch { repository.update.collect { update -> _state.update { it.copy(update = update) } } }
        viewModelScope.launch {
            repository.protocolMismatch.collect { mismatch -> _state.update { it.copy(protocolMismatch = mismatch) } }
        }
        viewModelScope.launch {
            repository.pendingInstall.collect { path -> _state.update { it.copy(pendingInstall = path) } }
        }
        viewModelScope.launch {
            repository.installErrors.collect { message ->
                _messages.send(
                    message?.let { UiText.res(R.string.update_install_failed, it) }
                        ?: UiText.res(R.string.update_install_failed_unknown),
                )
            }
        }
        viewModelScope.launch {
            while (isActive) {
                delay(30_000)
                _state.update { it.copy(nowMs = System.currentTimeMillis()) }
            }
        }
    }

    fun dismissInvitation(code: String) = repository.dismissInvitation(code)

    val updateActions = UpdateActions(
        checkNow = { updateCall { repository.updateCheck(manual = true) } },
        retry = { updateCall { repository.updateRetry() } },
        updateNow = { updateCall { repository.updateNow() } },
        install = { updateCall { repository.updateInstall() } },
        setCheck = { on ->
            updateCall {
                repository.updateSetCheck(on)
                container.settings.setUpdatesCheck(on)
                if (on) repository.updateCheck(manual = true)
            }
        },
        setAuto = { on ->
            updateCall {
                repository.updateSetAuto(on)
                container.settings.setUpdatesAuto(on)
            }
        },
        setInterval = { hours -> viewModelScope.launch { container.settings.setUpdatesInterval(hours) } },
    )

    fun installHandled() = repository.installHandled()

    fun installFailed(message: String?) = repository.installFailed(message)

}
