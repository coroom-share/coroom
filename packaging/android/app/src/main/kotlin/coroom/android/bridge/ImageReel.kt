package coroom.android.bridge

import android.graphics.Bitmap
import coroom.android.Native
import java.nio.ByteBuffer

class ImageReel private constructor(private val handle: Long, val width: Int, val height: Int) : AutoCloseable {
    private val pixels = ByteBuffer.allocateDirect(width * height * BYTES_PER_PIXEL)

    fun next(): Long? = runCatching { Native.nextFrame(handle, pixels) }.getOrNull()?.takeIf { it >= 0 }

    fun copyTo(bitmap: Bitmap) {
        pixels.rewind()
        bitmap.copyPixelsFromBuffer(pixels)
    }

    override fun close() {
        runCatching { Native.closeImage(handle) }
    }

    companion object {
        private const val BYTES_PER_PIXEL = 4

        fun open(id: String, side: Int, moving: Boolean): ImageReel? {
            val opened = runCatching { Native.openImage(id, side, moving) }.getOrNull() ?: return null
            val (handle, width, height) = opened
            return runCatching { ImageReel(handle, width.toInt(), height.toInt()) }
                .onFailure { Native.closeImage(handle) }
                .getOrNull()
        }
    }
}
