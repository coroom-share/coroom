package coroom.android.bridge

import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.put

suspend fun CoroomRepository.updateConfigure(
    dir: String,
    check: Boolean,
    auto: Boolean,
    intervalHours: Int,
    lastCheck: Long?,
    noticeOnly: Boolean,
) {
    _update.value = callAs("update_configure", UpdateState.serializer()) {
        put("dir", dir)
        put("check", check)
        put("auto", auto)
        put("interval_hours", intervalHours)
        put("last_check", lastCheck)
        put("notice_only", noticeOnly)
    }
}

suspend fun CoroomRepository.updateCheck(manual: Boolean) {
    _update.value = callAs("update_check", UpdateState.serializer()) { put("manual", manual) }
}

suspend fun CoroomRepository.updateCheckExtra() {
    _update.value = callAs("update_check", UpdateState.serializer()) { put("extra", true) }
}

suspend fun CoroomRepository.updateSetMetered(on: Boolean) {
    _update.value = callAs("update_set_metered", UpdateState.serializer()) { put("on", on) }
}

suspend fun CoroomRepository.updateSetCheck(on: Boolean) {
    _update.value = callAs("update_set_check", UpdateState.serializer()) { put("on", on) }
}

suspend fun CoroomRepository.updateSetAuto(on: Boolean) {
    _update.value = callAs("update_set_auto", UpdateState.serializer()) { put("on", on) }
}

suspend fun CoroomRepository.updateRetry() {
    _update.value = callAs("update_retry", UpdateState.serializer())
}

suspend fun CoroomRepository.updateNow() {
    _update.value = callAs("update_now", UpdateState.serializer())
}

suspend fun CoroomRepository.updateInstall() {
    _pendingInstall.value = callText("update_install")
}

fun CoroomRepository.installHandled() {
    _pendingInstall.value = null
}

fun CoroomRepository.installFailed(message: String?) {
    _installErrors.tryEmit(message)
}
