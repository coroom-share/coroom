package coroom.android.ui.main

import androidx.lifecycle.viewModelScope
import coroom.android.R
import coroom.android.bridge.BridgeException
import coroom.android.bridge.TouchMode
import coroom.android.bridge.logFiles
import coroom.android.bridge.logout
import coroom.android.bridge.pads
import coroom.android.ui.UiText
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

internal fun MainViewModel.refreshBridgePads() {
    viewModelScope.launch {
        val pads = runCatching { repository.pads() }.getOrNull()
        if (pads != null) _state.update { it.copy(bridgePads = pads) }
    }
}

fun MainViewModel.setTouchMode(mode: TouchMode) {
    viewModelScope.launch { container.settings.setTouchMode(mode) }
}

fun MainViewModel.setGameVolume(percent: Int) {
    viewModelScope.launch { container.settings.setGameVolume(percent) }
}

fun MainViewModel.setJoinMuted(muted: Boolean) {
    viewModelScope.launch { container.settings.setJoinMuted(muted) }
}

fun MainViewModel.setNotifyInvitations(notify: Boolean) {
    viewModelScope.launch { container.settings.setNotifyInvitations(notify) }
}

fun MainViewModel.markAskedNotifications() {
    viewModelScope.launch { container.settings.setAskedNotifications() }
}

fun MainViewModel.notificationsDenied() {
    viewModelScope.launch {
        container.settings.setNotifyInvitations(false)
        _messages.send(UiText.res(R.string.message_notifications_denied))
    }
}

fun MainViewModel.shareLog() {
    viewModelScope.launch {
        try {
            val files = repository.logFiles()
            if (files.isEmpty()) _messages.send(UiText.res(R.string.log_share_empty)) else _logShares.send(files)
        } catch (error: BridgeException) {
            _messages.send(UiText.Raw(error.message.orEmpty()))
        }
    }
}

fun MainViewModel.logout() {
    viewModelScope.launch {
        try {
            repository.logout()
            container.settings.setHasSavedSession(false)
        } catch (error: BridgeException) {
            _messages.send(UiText.Raw(error.message.orEmpty()))
        }
    }
}
