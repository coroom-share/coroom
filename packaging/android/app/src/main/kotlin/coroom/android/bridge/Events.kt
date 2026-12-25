package coroom.android.bridge

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

sealed interface CoroomEvent {
    @Serializable
    data class ServerStatus(
        val online: Boolean = false,
        @SerialName("rtt_ms") val rttMs: Double? = null,
    ) : CoroomEvent

    @Serializable
    data class Invited(
        @SerialName("from_user") val fromUser: Long = 0,
        @SerialName("from_name") val fromName: String = "",
        val code: String = "",
    ) : CoroomEvent

    @Serializable
    data class Presence(val user: Long = 0, val online: Boolean = false) : CoroomEvent

    @Serializable
    data class ActivityChanged(val user: Long = 0, val activity: String? = null) : CoroomEvent

    @Serializable
    data class AvatarChanged(val user: Long = 0, val avatar: Long? = null) : CoroomEvent

    @Serializable
    data class OwnRooms(val rooms: List<OwnRoom> = emptyList()) : CoroomEvent

    @Serializable
    data class JoinRequested(
        @SerialName("from_user") val fromUser: Long = 0,
        @SerialName("from_name") val fromName: String = "",
    ) : CoroomEvent

    @Serializable
    data class JoinDeclined(
        @SerialName("from_user") val fromUser: Long = 0,
        @SerialName("from_name") val fromName: String = "",
    ) : CoroomEvent

    @Serializable
    data class FriendRequested(
        @SerialName("from_user") val fromUser: Long = 0,
        @SerialName("from_name") val fromName: String = "",
    ) : CoroomEvent

    @Serializable
    data class JoinRequestFailed(val message: String? = null) : CoroomEvent

    @Serializable
    data class Joined(
        @SerialName("host_name") val hostName: String = "",
        @SerialName("safety_number") val safetyNumber: String = "",
    ) : CoroomEvent

    @Serializable
    data class Connected(val relayed: Boolean = false) : CoroomEvent

    @Serializable
    data class Quality(
        @SerialName("rtt_ms") val rttMs: Double = 0.0,
        val level: String = "",
    ) : CoroomEvent

    @Serializable
    data class Reconnecting(
        val attempt: Int = 0,
        val of: Int = 0,
        @SerialName("retry_in_ms") val retryInMs: Long = 0,
        val reason: String = "",
    ) : CoroomEvent

    @Serializable
    data class Reconnected(val relayed: Boolean = false) : CoroomEvent

    @Serializable
    data class VideoCodec(val codec: String = "", val detail: String = "") : CoroomEvent

    @Serializable
    data class Trouble(val kind: String = "", val active: Boolean = false) : CoroomEvent

    @Serializable
    data class Members(val members: List<Member> = emptyList()) : CoroomEvent

    @Serializable
    data class Chat(
        val guest: Int = 0,
        val name: String = "",
        val text: String = "",
        @SerialName("at_unix_ms") val atUnixMs: Long = 0,
        val own: Boolean = false,
        val image: ChatImage? = null,
    ) : CoroomEvent {
        val message: ChatMessage get() = ChatMessage(guest, name, text, atUnixMs, own, image)
    }

    @Serializable
    data class ChatHistory(val messages: List<ChatMessage> = emptyList()) : CoroomEvent

    data object ChatCleared : CoroomEvent

    @Serializable
    data class ChatRejected(val reason: String = "") : CoroomEvent

    @Serializable
    data class ImageChanged(val id: String = "", val progress: ImageProgress = ImageProgress()) : CoroomEvent

    @Serializable
    data class Outbox(val images: List<OutgoingImage> = emptyList()) : CoroomEvent

    @Serializable
    data class MoveToRoom(
        val code: String = "",
        @SerialName("host_name") val hostName: String = "",
    ) : CoroomEvent

    @Serializable
    data class Warning(val sentence: String = "") : CoroomEvent

    @Serializable
    data class Ended(val error: String? = null) : CoroomEvent

    @Serializable
    data class Rumble(
        @SerialName("device_id") val deviceId: Int = 0,
        val slot: Int? = null,
        val strong: Int = 0,
        val weak: Int = 0,
    ) : CoroomEvent

    @Serializable
    data class PadState(
        val slot: Int = 0,
        val pad: String? = null,
        val connected: Int = 0,
        val raw: Boolean? = null,
        val host: String? = null,
        val note: String? = null,
    ) : CoroomEvent

    @Serializable
    data class Permissions(
        @SerialName("keyboard_mouse") val keyboardMouse: Boolean = false,
        @SerialName("gamepad_slot") val gamepadSlot: Int? = null,
    ) : CoroomEvent

    @Serializable
    data class JoinProgress(val step: String = "", val done: Boolean = false) : CoroomEvent

    data class Update(val state: UpdateState) : CoroomEvent

    @Serializable
    data class UpdateInstall(val path: String = "") : CoroomEvent

    @Serializable
    data class ProtocolMismatch(
        val host: String = "",
        val kind: String = "",
        val server: Int = 0,
        val client: Int = 0,
    ) : CoroomEvent {
        val gap: ProtocolGap get() = ProtocolGap(kind, server, client)
    }
}

val CoroomEvent.isRoomEvent: Boolean
    get() = when (this) {
        is CoroomEvent.Joined, is CoroomEvent.Connected, is CoroomEvent.Quality,
        is CoroomEvent.Reconnecting, is CoroomEvent.Reconnected, is CoroomEvent.VideoCodec, is CoroomEvent.Trouble,
        is CoroomEvent.Members, is CoroomEvent.Chat, is CoroomEvent.ChatHistory,
        CoroomEvent.ChatCleared, is CoroomEvent.ChatRejected, is CoroomEvent.ImageChanged,
        is CoroomEvent.Outbox, is CoroomEvent.MoveToRoom,
        is CoroomEvent.Warning, is CoroomEvent.Ended, is CoroomEvent.JoinProgress,
        is CoroomEvent.Permissions, is CoroomEvent.PadState,
        -> true
        else -> false
    }
