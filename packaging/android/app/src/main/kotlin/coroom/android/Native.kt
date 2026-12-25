package coroom.android

import android.view.Surface
import java.nio.ByteBuffer

object Native {
    init {
        System.loadLibrary("coroom_android")
    }

    @JvmStatic external fun init(filesDir: String, secret: ByteArray, device: String): String?

    @JvmStatic external fun call(method: String, args: String): String

    @JvmStatic external fun nextEvent(timeoutMs: Long): String?

    @JvmStatic external fun addImage(key: Long, source: ByteArray): String

    @JvmStatic external fun addPixels(key: Long, pixels: ByteBuffer, width: Int, height: Int): String

    @JvmStatic external fun openImage(id: String, maxSide: Int, moving: Boolean): LongArray?

    @JvmStatic external fun nextFrame(image: Long, pixels: ByteBuffer): Long

    @JvmStatic external fun closeImage(image: Long)

    @JvmStatic external fun imageBytes(id: String): ByteArray?

    @JvmStatic external fun setSurface(surface: Surface?, width: Int, height: Int)

    @JvmStatic external fun touch(
        actionMasked: Int,
        actionPointerId: Int,
        ids: IntArray,
        xs: FloatArray,
        ys: FloatArray,
        eventTimeMs: Long,
    ): Long

    @JvmStatic external fun touchTick(timeMs: Long): Long

    @JvmStatic external fun cursor(): LongArray?

    @JvmStatic external fun cursorShape(shapeId: Long): IntArray?

    @JvmStatic external fun key(
        deviceId: Int,
        keyCode: Int,
        scanCode: Int,
        down: Boolean,
        fromPad: Boolean,
        eventTimeMs: Long,
    ): Boolean

    @JvmStatic external fun text(text: String): Boolean

    @JvmStatic external fun mouseMove(dx: Float, dy: Float)

    @JvmStatic external fun mouseButton(button: Int, down: Boolean): Boolean

    @JvmStatic external fun mouseWheel(h: Float, v: Float)

    @JvmStatic external fun mouseRelease()

    @JvmStatic external fun padMotion(deviceId: Int, axes: FloatArray, eventTimeMs: Long): Boolean

    @JvmStatic external fun padAdded(deviceId: Int, vendorId: Int, productId: Int, name: String, descriptor: String)

    @JvmStatic external fun padRemoved(deviceId: Int)
}
