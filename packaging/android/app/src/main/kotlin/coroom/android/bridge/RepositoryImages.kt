package coroom.android.bridge

import android.net.Uri
import android.util.Log
import coroom.android.Native
import coroom.android.R
import coroom.android.platform.PickedImages
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.put

const val TRAY_MAX = 4

private val lastKey = AtomicLong()

fun nextImageKey(): Long = lastKey.incrementAndGet()

suspend fun CoroomRepository.addImage(key: Long, picked: Uri, wanted: () -> Boolean) {
    val read = withContext(Dispatchers.IO) {
        logged("reading a picked image") { PickedImages.read(context.contentResolver, picked, wanted) }
    }
    val source = read.getOrElse { throw BridgeException(context.getString(R.string.image_unreadable)) }
        ?: throw BridgeException(context.getString(R.string.chat_error_image_too_large))
    imagePermits.withPermit { if (wanted()) prepareImage(key, source, wanted) }
}

private suspend fun CoroomRepository.prepareImage(key: Long, source: ByteArray, wanted: () -> Boolean) {
    try {
        answered("add_image") { Native.addImage(key, source) }
    } catch (error: BridgeException) {
        if (error.code != IMAGE_UNDECODED) throw error
        val decoded = withContext(Dispatchers.Default) { logged("decoding a picked image") { PickedImages.decode(source) } }
        val pixels = decoded.getOrElse { throw error }
        if (!wanted()) return
        answered("add_pixels") { Native.addPixels(key, pixels.rgba, pixels.width, pixels.height) }
    }
}

suspend fun CoroomRepository.retryImage(key: Long) {
    call("retry_image") { put("key", key) }
}

suspend fun CoroomRepository.removeImage(key: Long) {
    call("remove_image") { put("key", key) }
}

suspend fun CoroomRepository.fetchImage(id: String) {
    call("fetch_image") { put("id", id) }
}

suspend fun CoroomRepository.saveImage(id: String, target: Uri): Boolean = withContext(Dispatchers.IO) {
    val resolver = context.contentResolver
    val new = PickedImages.isEmpty(resolver, target)
    logged("saving an image") {
        val bytes = checkNotNull(Native.imageBytes(id))
        checkNotNull(resolver.openOutputStream(target, "wt")).use { it.write(bytes) }
    }.onFailure { if (new) PickedImages.discard(resolver, target) }.isSuccess
}

private inline fun <T> logged(what: String, action: () -> T): Result<T> =
    runCatching(action).onFailure { Log.w(LOG_TAG, "$what failed", it) }

private const val IMAGE_UNDECODED = "image_undecoded"
