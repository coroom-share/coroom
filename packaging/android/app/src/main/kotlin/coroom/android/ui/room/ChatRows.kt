package coroom.android.ui.room

import coroom.android.bridge.ChatImage
import coroom.android.bridge.ChatMessage
import coroom.android.bridge.ImageProgress
import coroom.android.bridge.ImageState
import coroom.android.bridge.OutgoingImage

sealed interface ChatRow {
    val key: Any

    data class Said(override val key: Long, val message: ChatMessage) : ChatRow

    data class Leaving(val out: OutgoingImage) : ChatRow {
        override val key: Any get() = "leaving-${out.key}"
    }
}

data class TrayTile(val key: Long, val image: ChatImage?)

data class ShownImage(val message: ChatMessage, val image: ChatImage)

private val OutgoingImage.state: ImageState get() = image.progress.state

val RoomUiState.tray: List<TrayTile>
    get() {
        val waiting = outbox.filter { it.state == ImageState.Tray }.map { TrayTile(it.key, it.image) }
        return (waiting + preparing.map { TrayTile(it, image = null) }).sortedBy { it.key }
    }

val RoomUiState.leaving: List<OutgoingImage>
    get() = outbox.filter { out ->
        out.state != ImageState.Tray && chat.none { it.own && it.image?.id == out.image.id }
    }

val RoomUiState.newestFirst: List<ChatRow>
    get() {
        val oldest = chatCount - chat.size
        val leaving = leaving.asReversed().groupBy { (failedAfter[it.key] ?: chatCount).coerceAtLeast(oldest) }
        return buildList {
            for (count in chatCount downTo oldest) {
                leaving[count]?.forEach { add(ChatRow.Leaving(it)) }
                if (count > oldest) add(ChatRow.Said(count, chat[(count - oldest - 1).toInt()]))
            }
        }
    }

val RoomUiState.viewable: List<ShownImage>
    get() = chat.mapNotNull { message -> message.image?.let { ShownImage(message, it) } }
        .filter { progressOf(it.image).state == ImageState.Ready }
        .distinctBy { it.image.id }

fun RoomUiState.progressOf(image: ChatImage): ImageProgress = imageProgress[image.id] ?: image.progress

internal fun RoomUiState.withMessage(message: ChatMessage): RoomUiState = copy(
    chat = (chat + message).takeLast(MAX_CHAT),
    chatCount = chatCount + 1,
    unreadChat = unreadChat || (panel != Panel.Chat && !message.own),
    chatError = if (message.own) null else chatError,
    imageProgress = message.image?.let { imageProgress - it.id } ?: imageProgress,
)

internal fun RoomUiState.withHistory(messages: List<ChatMessage>): RoomUiState {
    val count = chatCount + messages.size
    return copy(
        chat = messages.takeLast(MAX_CHAT),
        chatCount = count,
        unreadChat = unreadChat && messages.isNotEmpty(),
        imageProgress = emptyMap(),
        failedAfter = failedAfter.mapValues { count },
    )
}

internal fun RoomUiState.withOutbox(images: List<OutgoingImage>): RoomUiState = copy(
    outbox = images,
    preparing = preparing - images.map { it.key }.toSet(),
    failedAfter = failedPlaces(images),
)

private fun RoomUiState.failedPlaces(images: List<OutgoingImage>): Map<Long, Long> = buildMap {
    var waiting = false
    for (out in images) {
        if (out.state == ImageState.Sending) waiting = true
        if (out.state != ImageState.Failed) continue
        val place = failedAfter[out.key] ?: chatCount.takeUnless { waiting }
        if (place != null) put(out.key, place)
    }
}

internal fun RoomUiState.withoutImages(): RoomUiState =
    copy(outbox = emptyList(), preparing = emptySet(), failedAfter = emptyMap(), imageProgress = emptyMap(), viewing = null)

internal fun RoomUiState.failedSince(before: RoomUiState): Boolean {
    val known = before.outbox.filter { it.state == ImageState.Failed }.map { it.key }.toSet()
    return outbox.any { it.state == ImageState.Failed && it.key !in known }
}
