package coroom.android.ui.room

import android.net.Uri
import androidx.lifecycle.viewModelScope
import coroom.android.R
import coroom.android.bridge.BridgeException
import coroom.android.bridge.OutgoingImage
import coroom.android.bridge.TRAY_MAX
import coroom.android.bridge.addImage
import coroom.android.bridge.fetchImage
import coroom.android.bridge.nextImageKey
import coroom.android.bridge.removeImage
import coroom.android.bridge.retryImage
import coroom.android.bridge.saveImage
import coroom.android.ui.UiText
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.flow.updateAndGet
import kotlinx.coroutines.launch

internal fun RoomViewModel.onOutbox(images: List<OutgoingImage>) {
    val before = _state.value
    val after = _state.updateAndGet { it.withOutbox(images) }
    if (!after.failedSince(before)) return
    if (after.panel != Panel.Chat) _state.update { it.copy(unreadChat = true) }
    if (after.panel != Panel.Chat || after.viewing != null) showNotice(UiText.res(R.string.chat_image_not_sent))
}

private fun RoomViewModel.trayFull(): String = container.app.getString(R.string.image_tray_full)

private fun RoomViewModel.free(): Int = (TRAY_MAX - _state.value.tray.size).coerceAtLeast(0)

internal fun RoomViewModel.canAttach(): Boolean {
    val free = free() > 0
    if (!free) _state.update { it.copy(chatError = trayFull()) }
    return free
}

internal fun RoomViewModel.attach(picked: List<Uri>) {
    val taken = picked.take(free()).associateBy { nextImageKey() }
    val left = if (taken.size < picked.size) trayFull() else null
    _state.update { it.copy(preparing = it.preparing + taken.keys, chatError = left) }
    for ((key, uri) in taken) viewModelScope.launch { prepare(key, uri) }
}

private suspend fun RoomViewModel.prepare(key: Long, picked: Uri) {
    try {
        repository.addImage(key, picked) { key in _state.value.preparing }
    } catch (error: BridgeException) {
        _state.update { if (key in it.preparing) it.copy(preparing = it.preparing - key, chatError = error.message) else it }
    }
}

private fun RoomViewModel.imageCall(call: suspend () -> Unit) {
    viewModelScope.launch {
        try {
            call()
        } catch (error: BridgeException) {
            _state.update { it.copy(chatError = error.message) }
        }
    }
}

internal fun RoomViewModel.removeImage(key: Long) {
    _state.update { it.copy(preparing = it.preparing - key) }
    imageCall { repository.removeImage(key) }
}

internal fun RoomViewModel.retryImage(key: Long) = imageCall { repository.retryImage(key) }

internal fun RoomViewModel.fetchImage(id: String) = imageCall { repository.fetchImage(id) }

internal fun RoomViewModel.viewImage(id: String?) {
    _state.update { it.copy(viewing = id) }
}

internal fun RoomViewModel.saveImage(id: String, target: Uri) {
    viewModelScope.launch {
        if (!repository.saveImage(id, target)) showNotice(UiText.res(R.string.image_not_saved))
    }
}

internal fun RoomViewModel.pickerMissing() {
    showNotice(UiText.res(R.string.error_unknown))
}
