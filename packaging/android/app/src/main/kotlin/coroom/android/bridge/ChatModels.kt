package coroom.android.bridge

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class ChatMessage(
    val guest: Int = 0,
    val name: String = "",
    val text: String = "",
    @SerialName("at_unix_ms") val atUnixMs: Long = 0,
    val own: Boolean = false,
    val image: ChatImage? = null,
)

@Serializable
data class ChatImage(
    val id: String = "",
    val format: String = "",
    val width: Int = 0,
    val height: Int = 0,
    val preview: ImagePreview = ImagePreview(),
    val progress: ImageProgress = ImageProgress(),
) {
    val animated: Boolean get() = format == "gif"

    val mime: String get() = "image/$format"

    val extension: String get() = if (format == "jpeg") "jpg" else format
}

@Serializable
class ImagePreview(val width: Int = 0, val height: Int = 0, val argb: IntArray = IntArray(0))

@Serializable
data class ImageProgress(
    val state: ImageState = ImageState.Waiting,
    val done: Int = 0,
    val total: Int = 0,
) {
    val fraction: Float get() = if (total > 0) done.toFloat() / total else 0f
}

@Serializable
enum class ImageState {
    @SerialName("tray")
    Tray,

    @SerialName("sending")
    Sending,

    @SerialName("waiting")
    Waiting,

    @SerialName("fetching")
    Fetching,

    @SerialName("ready")
    Ready,

    @SerialName("failed")
    Failed,

    @SerialName("gone")
    Gone,
}

@Serializable
data class OutgoingImage(
    val key: Long = 0,
    val text: String = "",
    @SerialName("at_unix_ms") val atUnixMs: Long = 0,
    val image: ChatImage = ChatImage(),
    val error: String? = null,
)
