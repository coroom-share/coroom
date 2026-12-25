package coroom.android.bridge

import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.put

suspend fun CoroomRepository.lobbyStart() {
    val server = _account.value?.server ?: return
    lobbyMutex.withLock {
        if (lobbyServer == server) return
        call("lobby_start") { put("server", server) }
        lobbyServer = server
    }
}

suspend fun CoroomRepository.lobbyStop() {
    lobbyMutex.withLock {
        if (lobbyServer == null) return
        lobbyServer = null
        _serverStatus.value = null
        runCatching { call("lobby_stop") }
    }
}

suspend fun CoroomRepository.askToJoin(user: Long) {
    call("ask_to_join") { put("user", user) }
}

suspend fun CoroomRepository.join(code: String, mic: Boolean, muted: Boolean) {
    dismissInvitation(code)
    roomMutex.withLock {
        call("join") {
            put("code", code)
            put("server", _account.value?.server)
            put("mic", mic)
            put("muted", muted)
        }
    }
}

suspend fun CoroomRepository.leave() {
    roomMutex.withLock { runCatching { call("leave") } }
}

suspend fun CoroomRepository.sendChat(text: String) {
    call("send_chat") { put("text", text) }
}

suspend fun CoroomRepository.setTouchMode(mode: TouchMode) {
    call("set_touch_mode") { put("mode", mode.wire) }
}

suspend fun CoroomRepository.setGameVolume(percent: Int) {
    call("set_game_volume") { put("percent", percent.coerceIn(0, 200)) }
}

suspend fun CoroomRepository.setMicMuted(muted: Boolean) {
    call("set_mic_muted") { put("muted", muted) }
}

suspend fun CoroomRepository.setVideoPaused(paused: Boolean) {
    call("set_video_paused") { put("paused", paused) }
}

suspend fun CoroomRepository.logFiles(): List<String> = callAs("log_files", ListSerializer(String.serializer()))

suspend fun CoroomRepository.stats(): RoomStats? {
    val ok = call("stats")
    if (ok is JsonNull) return null
    return decode(ok, RoomStats.serializer())
}

suspend fun CoroomRepository.pads(): List<BridgePad> = callAs("pads", ListSerializer(BridgePad.serializer()))
