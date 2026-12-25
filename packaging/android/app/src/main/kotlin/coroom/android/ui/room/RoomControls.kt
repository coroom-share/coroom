package coroom.android.ui.room

import androidx.lifecycle.viewModelScope
import coroom.android.R
import coroom.android.bridge.BridgeException
import coroom.android.bridge.TouchMode
import coroom.android.bridge.logFiles
import coroom.android.bridge.sendChat
import coroom.android.bridge.setMicMuted
import coroom.android.bridge.setVideoPaused
import coroom.android.ui.UiText
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

fun RoomViewModel.clearNotice(seq: Int) {
    _state.update { if (it.noticeSeq == seq) it.copy(notice = null) else it }
}

fun RoomViewModel.revealOverlay() {
    _state.update { it.copy(overlayShown = true) }
    overlayJob?.cancel()
    overlayJob = viewModelScope.launch {
        delay(OVERLAY_HIDE_MS)
        _state.update { it.copy(overlayShown = false) }
    }
}

fun RoomViewModel.toggleMic() {
    revealOverlay()
    val state = _state.value
    if (state.micMuted && !micAllowed) {
        _commands.trySend(RoomCommand.RequestMic)
        return
    }
    setMicMuted(!state.micMuted)
}

fun RoomViewModel.micPermissionResult(granted: Boolean) {
    if (granted) {
        micAllowed = true
        _state.update { it.copy(micAvailable = true) }
        setMicMuted(false)
    } else {
        showNotice(UiText.res(R.string.room_mic_denied))
    }
}

internal fun RoomViewModel.setMicMuted(muted: Boolean) {
    _state.update { it.copy(micMuted = muted) }
    viewModelScope.launch {
        try {
            repository.setMicMuted(muted)
        } catch (error: BridgeException) {
            _state.update { it.copy(micMuted = !muted) }
            showNotice(UiText.Raw(error.message.orEmpty()))
        }
    }
}

fun RoomViewModel.toggleVideo() {
    revealOverlay()
    val off = !_state.value.videoOff
    _state.update { it.copy(videoOff = off, keyboardVisible = if (off) false else it.keyboardVisible) }
    viewModelScope.launch {
        try {
            repository.setVideoPaused(off)
        } catch (error: BridgeException) {
            _state.update { if (it.videoOff == off) it.copy(videoOff = !off) else it }
            showNotice(UiText.Raw(error.message.orEmpty()))
        }
    }
}

fun RoomViewModel.cycleTouchMode() {
    revealOverlay()
    val next = if (_state.value.touchMode == TouchMode.Trackpad) TouchMode.Direct else TouchMode.Trackpad
    _state.update { it.copy(touchMode = next) }
    viewModelScope.launch { container.settings.setTouchMode(next) }
}

fun RoomViewModel.setKeyboardVisible(visible: Boolean) {
    _state.update { it.copy(keyboardVisible = visible) }
    revealOverlay()
}

fun RoomViewModel.togglePanel(panel: Panel) {
    revealOverlay()
    _state.update {
        val next = if (it.panel == panel) Panel.None else panel
        it.copy(panel = next, unreadChat = if (next == Panel.Chat) false else it.unreadChat)
    }
}

fun RoomViewModel.closePanel() {
    _state.update { it.copy(panel = Panel.None, viewing = null) }
    revealOverlay()
}

fun RoomViewModel.sendChat() {
    val text = draft.value.trim()
    if (text.isEmpty() && _state.value.tray.isEmpty()) return
    draft.value = ""
    viewModelScope.launch {
        try {
            repository.sendChat(text)
            _state.update { it.copy(chatError = null) }
        } catch (error: BridgeException) {
            if (draft.value.isEmpty()) draft.value = text
            _state.update { it.copy(chatError = error.message) }
        }
    }
}

fun RoomViewModel.shareLog() {
    viewModelScope.launch {
        try {
            val files = repository.logFiles()
            if (files.isEmpty()) showNotice(UiText.res(R.string.log_share_empty)) else _commands.send(RoomCommand.ShareLog(files))
        } catch (error: BridgeException) {
            showNotice(UiText.Raw(error.message.orEmpty()))
        }
    }
}

fun RoomViewModel.logShareFailed(empty: Boolean) {
    showNotice(UiText.res(if (empty) R.string.log_share_empty else R.string.log_share_failed))
}

fun RoomViewModel.askLeave(ask: Boolean) {
    _state.update { it.copy(confirmLeave = ask) }
    revealOverlay()
}
