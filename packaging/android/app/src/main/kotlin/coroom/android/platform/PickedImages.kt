package coroom.android.platform

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.net.Uri
import android.provider.DocumentsContract
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

class PickedPixels(val rgba: ByteBuffer, val width: Int, val height: Int)

object PickedImages {
    fun read(resolver: ContentResolver, uri: Uri, wanted: () -> Boolean): ByteArray? =
        checkNotNull(resolver.openInputStream(uri)).use { input ->
            val read = ByteArrayOutputStream()
            val chunk = ByteArray(CHUNK)
            var count = input.read(chunk)
            while (count >= 0 && read.size() <= MAX_SOURCE_BYTES && wanted()) {
                read.write(chunk, 0, count)
                count = input.read(chunk)
            }
            if (count < 0) read.toByteArray() else null
        }

    fun decode(source: ByteArray): PickedPixels {
        val decoded = ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(source))) { decoder, info, _ ->
            val (width, height) = info.size.width to info.size.height
            val budget = min(sqrt(MAX_PIXELS / width / height), MAX_SIDE / max(width, height))
            val scale = min(1.0, budget)
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
            decoder.setTargetSize((width * scale).toInt().coerceAtLeast(1), (height * scale).toInt().coerceAtLeast(1))
        }
        val bitmap = if (decoded.config == Bitmap.Config.ARGB_8888) decoded else decoded.copy(Bitmap.Config.ARGB_8888, false)
        val rgba = ByteBuffer.allocateDirect(bitmap.width * bitmap.height * BYTES_PER_PIXEL)
        bitmap.copyPixelsToBuffer(rgba)
        return PickedPixels(rgba, bitmap.width, bitmap.height)
    }

    fun isEmpty(resolver: ContentResolver, document: Uri): Boolean =
        runCatching { resolver.openFileDescriptor(document, "r")?.use { it.statSize } == 0L }.getOrDefault(false)

    fun discard(resolver: ContentResolver, document: Uri) {
        runCatching { DocumentsContract.deleteDocument(resolver, document) }
    }

    private const val MAX_SOURCE_BYTES = 40 * 1024 * 1024
    private const val MAX_PIXELS = 4.0 * 1024 * 1024
    private const val MAX_SIDE = 8192.0
    private const val CHUNK = 64 * 1024
    private const val BYTES_PER_PIXEL = 4
}
