package coroom.android.ui.room

import coroom.android.R
import coroom.android.bridge.CoroomEvent
import coroom.android.bridge.join
import coroom.android.ui.UiText
import coroom.android.ui.components.forgetPictures
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.update

internal suspend fun RoomViewModel.onEvent(event: CoroomEvent) {
    when (event) {
        is CoroomEvent.JoinProgress -> {
            val step = JoinStep.entries.firstOrNull { it.wire == event.step } ?: return
            _state.update { state ->
                val steps = state.steps.toMutableMap()
                JoinStep.entries.filter { it.ordinal < step.ordinal }.forEach { steps[it] = StepState.Done }
                steps[step] = if (event.done) StepState.Done else StepState.Active
                state.copy(steps = steps)
            }
        }
        is CoroomEvent.Joined -> {
            _state.update {
                it.copy(
                    phase = RoomPhase.InRoom,
                    hostName = event.hostName.ifBlank { it.hostName },
                    safetyNumber = event.safetyNumber.ifBlank { null },
                    steps = JoinStep.entries.associateWith { StepState.Done },
                )
            }
            startStats()
            revealOverlay()
        }
        is CoroomEvent.Connected -> _state.update { it.copy(relayed = event.relayed) }
        is CoroomEvent.Quality -> _state.update {
            it.copy(quality = LinkQuality.parse(event.level) ?: it.quality, rttMs = event.rttMs)
        }
        is CoroomEvent.Reconnecting -> _state.update { it.copy(reconnecting = event) }
        is CoroomEvent.Reconnected -> {
            _state.update { it.copy(reconnecting = null, relayed = event.relayed) }
            revealOverlay()
        }
        is CoroomEvent.VideoCodec -> _state.update { it.copy(codec = event.codec, codecDetail = event.detail) }
        is CoroomEvent.Trouble -> onTrouble(event)
        is CoroomEvent.Members -> _state.update { state ->
            val host = event.members.firstOrNull { it.guest == 0 }?.name
            state.copy(members = event.members, hostName = state.hostName ?: host)
        }
        is CoroomEvent.Chat -> _state.update { it.withMessage(event.message) }
        is CoroomEvent.ChatHistory -> _state.update { it.withHistory(event.messages) }
        CoroomEvent.ChatCleared -> {
            forgetPictures()
            _state.update { it.copy(chat = emptyList(), unreadChat = false, imageProgress = emptyMap(), viewing = null) }
        }
        is CoroomEvent.ImageChanged -> _state.update { it.copy(imageProgress = it.imageProgress + (event.id to event.progress)) }
        is CoroomEvent.Outbox -> onOutbox(event.images)
        is CoroomEvent.ChatRejected -> _state.update { it.copy(chatError = event.reason) }
        is CoroomEvent.Permissions -> onPermissions(event)
        is CoroomEvent.PadState -> onPadState(event)
        is CoroomEvent.Warning -> showNotice(UiText.Raw(event.sentence))
        is CoroomEvent.MoveToRoom -> {
            _state.update {
                it.copy(
                    code = event.code,
                    hostName = event.hostName.ifBlank { it.hostName },
                    hostUser = null,
                    hostAvatar = null,
                    phase = RoomPhase.Joining,
                    steps = JoinStep.entries.associateWith { StepState.Pending },
                    reconnecting = null,
                    chat = emptyList(),
                    members = emptyList(),
                    permissions = null,
                ).withoutImages()
            }
            join()
        }
        is CoroomEvent.Ended -> {
            statsJob?.cancel()
            val error = event.error
            if (error == null) {
                left = true
                finish(RoomCommand.Finish)
            } else if (_state.value.phase == RoomPhase.Joining) {
                left = true
                finish(RoomCommand.JoinFailed(_state.value.code, error))
            } else {
                _state.update {
                    it.copy(
                        phase = RoomPhase.Failed(
                            error,
                            wasInRoom = it.phase == RoomPhase.InRoom,
                            lostConnection = it.reconnecting != null || TROUBLE_GAVE_UP in it.troubles,
                        ),
                        panel = Panel.None,
                        reconnecting = null,
                        keyboardVisible = false,
                    ).withoutImages()
                }
            }
        }
        else -> Unit
    }
}

internal fun RoomViewModel.onPermissions(event: CoroomEvent.Permissions) {
    val before = _state.value.permissions
    val now = InputPermissions(event.keyboardMouse, event.gamepadSlot)
    _state.update { it.copy(permissions = now, pad = if (now.gamepadSlot == null) null else it.pad) }
    val notice = when {
        now.gamepadSlot != null && now.gamepadSlot != before?.gamepadSlot ->
            UiText.res(R.string.room_notice_pad_given, now.gamepadSlot)
        now.gamepadSlot == null && before?.gamepadSlot != null -> UiText.res(R.string.room_notice_pad_taken)
        now.keyboardMouse && before?.keyboardMouse != true -> UiText.res(R.string.room_notice_keyboard_given)
        !now.keyboardMouse && before?.keyboardMouse == true -> UiText.res(R.string.room_notice_keyboard_taken)
        else -> null
    }
    notice?.let(::showNotice)
}

internal fun RoomViewModel.onPadState(event: CoroomEvent.PadState) {
    val before = _state.value.pad
    val now = PadInfo(event.slot, event.pad, event.connected, event.raw, event.host, event.note)
    _state.update { it.copy(pad = now) }
    val changed = before?.host != now.host || before?.pad != now.pad
    if (!changed) return
    val notice = when {
        now.host == "failed" -> UiText.res(R.string.pad_notice_failed)
        now.host == "paused" -> UiText.res(R.string.pad_notice_paused)
        else -> null
    }
    notice?.let(::showNotice)
    if (now.connected == 0 && (before?.connected ?: 0) > 0) _state.update { it.copy(padLostSeq = it.padLostSeq + 1) }
}

internal fun RoomViewModel.showNotice(text: UiText) {
    _state.update { it.copy(notice = text, noticeSeq = it.noticeSeq + 1) }
}

internal fun RoomViewModel.onTrouble(event: CoroomEvent.Trouble) {
    if (event.kind == TROUBLE_CONTROLLER && event.active) {
        _state.update { it.copy(padLostSeq = it.padLostSeq + 1) }
        return
    }
    _state.update { it.copy(troubles = if (event.active) it.troubles + event.kind else it.troubles - event.kind) }
}
