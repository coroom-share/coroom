package coroom.android.bridge

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

internal val BridgeJson = Json {
    ignoreUnknownKeys = true
    coerceInputValues = true
    isLenient = true
}

@Serializable
data class Account(
    val server: String = "",
    val username: String = "",
    @SerialName("display_name") val displayName: String = "",
    @SerialName("user_id") val userId: Long = 0,
    val avatar: Long? = null,
    val fingerprint: String? = null,
) {
    val shownName: String get() = displayName.ifBlank { username }

    val serverHost: String get() = displayHost(server)
}

@Serializable
data class ServerProbe(
    val name: String = "",
    val version: String = "",
    val protocol: Int = 0,
    val http3: Boolean = false,
    @SerialName("udp_reachable") val udpReachable: Boolean? = null,
    val fingerprint: String = "",
    val untrusted: String? = null,
    @SerialName("protocol_gap") val protocolGap: ProtocolGap? = null,
)

@Serializable
data class ProtocolGap(
    val kind: String = "",
    val server: Int = 0,
    val client: Int = 0,
) {
    val clientOlder: Boolean get() = kind == "client_older"
}

@Serializable
data class UpdateState(
    val stage: String = "idle",
    val version: String? = null,
    val url: String = "",
    val current: String = "",
    val percent: Int = 0,
    @SerialName("total_bytes") val totalBytes: Long? = null,
    val error: String? = null,
    val waiting: String? = null,
    @SerialName("room_open") val roomOpen: Boolean = false,
    @SerialName("can_install") val canInstall: Boolean = false,
    val auto: Boolean = true,
    val enabled: Boolean = true,
    val checking: Boolean = false,
    @SerialName("last_check") val lastCheck: Long? = null,
    @SerialName("check_error") val checkError: String? = null,
)

enum class FriendActivity {
    Idle,
    Hosting,
    Playing,
    ;

    companion object {
        fun parse(text: String?): FriendActivity = when (text?.lowercase()) {
            "hosting" -> Hosting
            "playing" -> Playing
            else -> Idle
        }
    }
}

@Serializable
data class Friend(
    val id: Long,
    val username: String = "",
    @SerialName("display_name") val displayName: String = "",
    val online: Boolean = false,
    val activity: String? = null,
    val avatar: Long? = null,
) {
    val shownName: String get() = displayName.ifBlank { username }
    val activityKind: FriendActivity get() = if (online) FriendActivity.parse(activity) else FriendActivity.Idle
}

@Serializable
data class FriendRequest(
    val id: Long,
    val user: Friend? = null,
    @SerialName("created_at") val createdAt: Long = 0,
) {
    val shownName: String get() = user?.shownName.orEmpty()
    val username: String get() = user?.username.orEmpty()
}

@Serializable
data class OwnRoom(
    val code: String = "",
    val device: String = "",
)

@Serializable
data class FriendsList(
    val friends: List<Friend> = emptyList(),
    val incoming: List<FriendRequest> = emptyList(),
    val outgoing: List<FriendRequest> = emptyList(),
)

@Serializable
data class RoomStats(
    @SerialName("rtt_ms") val rttMs: Double? = null,
    @SerialName("loss_percent") val lossPercent: Double? = null,
    @SerialName("target_kbps") val targetKbps: Double? = null,
    val relayed: Boolean? = null,
    val fps: Double? = null,
    val kbps: Double? = null,
    @SerialName("latency_ms") val latencyMs: Double? = null,
    @SerialName("latency_p95_ms") val latencyP95Ms: Double? = null,
)

@Serializable
data class BridgePad(
    @SerialName("device_id") val deviceId: Int = 0,
    val name: String = "",
    val vendor: Int = 0,
    val product: Int = 0,
)

@Serializable
data class DecoderInfo(
    val name: String,
    val mime: String,
    val hardware: Boolean,
    @SerialName("secure_required") val secureRequired: Boolean,
    @SerialName("low_latency") val lowLatency: Boolean,
    @SerialName("adaptive_playback") val adaptivePlayback: Boolean,
    @SerialName("max_width") val maxWidth: Int,
    @SerialName("max_height") val maxHeight: Int,
    @SerialName("max_fps") val maxFps: Int,
    @SerialName("achievable_fps") val achievableFps: Double? = null,
    val main10: Boolean,
    val yuv444: Boolean,
)

@Serializable
data class Member(
    val guest: Int = 0,
    val user: Long = 0,
    val name: String = "",
    val avatar: Long? = null,
    val you: Boolean = false,
)

@Serializable
data class ChatMessage(
    val guest: Int = 0,
    val name: String = "",
    val text: String = "",
    @SerialName("at_unix_ms") val atUnixMs: Long = 0,
    val own: Boolean = false,
)

enum class TouchMode(val wire: String) {
    Trackpad("trackpad"),
    Direct("direct"),
    ;

    companion object {
        fun fromWire(text: String?): TouchMode = entries.firstOrNull { it.wire == text } ?: Trackpad
    }
}

fun displayHost(server: String): String =
    server.trim().substringAfter("://").trimEnd('/')

fun formatFingerprint(fingerprint: String): String {
    val hex = fingerprint.substringAfter("sha256:", fingerprint)
        .filter { it.isDigit() || it.lowercaseChar() in 'a'..'f' }
        .uppercase()
    if (hex.isEmpty()) return fingerprint
    return hex.chunked(2).chunked(8).joinToString("\n") { it.joinToString(" ") }
}
