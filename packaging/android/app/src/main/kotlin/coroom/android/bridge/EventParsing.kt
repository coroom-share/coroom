package coroom.android.bridge

import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

fun parseEvent(text: String, sentences: Sentences): CoroomEvent? = try {
    val json = sentences.localized(BridgeJson.parseToJsonElement(text).jsonObject)
    when (json["type"]?.jsonPrimitive?.contentOrNull) {
        "server_status" -> json.decode(CoroomEvent.ServerStatus.serializer())
        "invited" -> json.decode(CoroomEvent.Invited.serializer())
        "presence" -> json.decode(CoroomEvent.Presence.serializer())
        "activity" -> json.decode(CoroomEvent.ActivityChanged.serializer())
        "avatar" -> json.decode(CoroomEvent.AvatarChanged.serializer())
        "own_rooms" -> json.decode(CoroomEvent.OwnRooms.serializer())
        "join_requested" -> json.decode(CoroomEvent.JoinRequested.serializer())
        "join_declined" -> json.decode(CoroomEvent.JoinDeclined.serializer())
        "friend_requested" -> json.decode(CoroomEvent.FriendRequested.serializer())
        "join_request_failed" -> json.decode(CoroomEvent.JoinRequestFailed.serializer())
        "joined" -> json.decode(CoroomEvent.Joined.serializer())
        "connected" -> json.decode(CoroomEvent.Connected.serializer())
        "quality" -> json.decode(CoroomEvent.Quality.serializer())
        "reconnecting" -> json.decode(CoroomEvent.Reconnecting.serializer())
        "reconnected" -> json.decode(CoroomEvent.Reconnected.serializer())
        "video_codec" -> json.decode(CoroomEvent.VideoCodec.serializer())
        "trouble" -> json.decode(CoroomEvent.Trouble.serializer())
        "members" -> json.decode(CoroomEvent.Members.serializer())
        "chat" -> json.decode(CoroomEvent.Chat.serializer())
        "chat_history" -> json.decode(CoroomEvent.ChatHistory.serializer())
        "chat_cleared" -> CoroomEvent.ChatCleared
        "chat_rejected" -> json.decode(CoroomEvent.ChatRejected.serializer())
        "chat_image" -> json.decode(CoroomEvent.ImageChanged.serializer())
        "chat_outbox" -> json.decode(CoroomEvent.Outbox.serializer())
        "move_to_room" -> json.decode(CoroomEvent.MoveToRoom.serializer())
        "warning" -> json.decode(CoroomEvent.Warning.serializer())
        "ended" -> json.decode(CoroomEvent.Ended.serializer())
        "rumble" -> json.decode(CoroomEvent.Rumble.serializer())
        "join_progress" -> json.decode(CoroomEvent.JoinProgress.serializer())
        "permissions" -> json.decode(CoroomEvent.Permissions.serializer())
        "pad_state" -> json.decode(CoroomEvent.PadState.serializer())
        "update" -> CoroomEvent.Update(json.decode(UpdateState.serializer()))
        "update_install" -> json.decode(CoroomEvent.UpdateInstall.serializer())
        "protocol_mismatch" -> json.decode(CoroomEvent.ProtocolMismatch.serializer())
        else -> null
    }
} catch (_: IllegalArgumentException) {
    null
}

private fun <T> JsonObject.decode(serializer: KSerializer<T>): T =
    BridgeJson.decodeFromJsonElement(serializer, this)
