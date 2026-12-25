package coroom.android.ui.room

import androidx.compose.runtime.mutableStateOf
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import coroom.android.AppContainer
import coroom.android.bridge.BridgeException
import coroom.android.bridge.CoroomEvent
import coroom.android.bridge.isRoomEvent
import coroom.android.bridge.join
import coroom.android.bridge.leave
import coroom.android.bridge.lobbyStop
import coroom.android.bridge.stats
import coroom.android.ui.components.forgetPictures
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

class RoomViewModel(
    internal val container: AppContainer,
    code: String,
    hostName: String?,
    hostUser: Long? = null,
    hostAvatar: Long? = null,
) : ViewModel() {
    internal val repository = container.repository
    internal val _state = MutableStateFlow(
        RoomUiState(
            code = code,
            hostName = hostName,
            hostUser = hostUser,
            hostAvatar = hostAvatar,
            self = container.repository.account.value,
        ),
    )
    val state: StateFlow<RoomUiState> = _state.asStateFlow()

    internal val draft = mutableStateOf("")

    internal val _commands = Channel<RoomCommand>(Channel.BUFFERED)
    val commands: Flow<RoomCommand> = _commands.receiveAsFlow()

    var started = false
        private set
    internal var left = false
    internal var micAllowed = false
    internal var statsJob: Job? = null
    internal var overlayJob: Job? = null

    init {
        repository.setInRoom(true)
        viewModelScope.launch {
            repository.events.filter { it.isRoomEvent }.collect(::onEvent)
        }
        viewModelScope.launch {
            repository.events.filterIsInstance<CoroomEvent.AvatarChanged>().collect { event ->
                _state.update { state ->
                    state.copy(
                        members = state.members.map { if (it.user == event.user) it.copy(avatar = event.avatar) else it },
                    )
                }
            }
        }
        viewModelScope.launch {
            container.settings.settings.collect { settings ->
                _state.update { it.copy(touchMode = settings.touchMode) }
            }
        }
        viewModelScope.launch {
            container.network.kind.collect { kind -> _state.update { it.copy(network = kind) } }
        }
    }

    fun start(mic: Boolean, joinMuted: Boolean) {
        if (started) return
        started = true
        micAllowed = mic
        _state.update { it.copy(micAvailable = mic, micMuted = joinMuted || !mic) }
        join()
    }

    internal fun join() {
        val code = _state.value.code
        viewModelScope.launch {
            repository.lobbyStop()
            try {
                repository.join(code, micAllowed)
            } catch (error: BridgeException) {
                _commands.send(RoomCommand.JoinFailed(code, error.message.orEmpty()))
            }
        }
    }

    fun retry() {
        _state.update {
            it.copy(
                phase = RoomPhase.Joining,
                steps = JoinStep.entries.associateWith { StepState.Pending },
                reconnecting = null,
                stats = null,
                videoOff = false,
            ).withoutImages()
        }
        join()
    }

    internal fun startStats() {
        statsJob?.cancel()
        statsJob = viewModelScope.launch {
            while (isActive) {
                val stats = runCatching { repository.stats() }.getOrNull()
                _state.update { it.copy(stats = stats ?: it.stats) }
                delay(STATS_PERIOD_MS)
            }
        }
    }

    fun leave() {
        left = true
        _state.update { it.copy(confirmLeave = false) }
        statsJob?.cancel()
        viewModelScope.launch { finish(RoomCommand.Finish) }
    }

    fun close() {
        left = true
        viewModelScope.launch { finish(RoomCommand.Finish) }
    }

    internal suspend fun finish(command: RoomCommand) {
        repository.leave()
        _commands.send(command)
    }

    override fun onCleared() {
        forgetPictures()
        if (!left) {
            container.scope.launch { repository.leave() }
        }
        repository.setInRoom(false)
    }
}
