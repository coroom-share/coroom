package coroom.android.ui.room

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.view.Choreographer
import android.view.View
import coroom.android.Native

class CursorView(context: Context) : View(context) {
    private class Shape(val bitmap: Bitmap, val hotX: Int, val hotY: Int, val scale: Float)

    private val shapes = HashMap<Long, Shape?>()
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val matrix = Matrix()
    private var lastSeq = Long.MIN_VALUE
    private var shape: Shape? = null
    private var x = 0f
    private var y = 0f
    private var visible = false
    private var running = false

    private val frame = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            if (!running) return
            poll()
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    init {
        isClickable = false
        isFocusable = false
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    fun start() {
        if (running) return
        running = true
        Choreographer.getInstance().postFrameCallback(frame)
    }

    fun stop() {
        running = false
        Choreographer.getInstance().removeFrameCallback(frame)
        if (visible) {
            visible = false
            invalidate()
        }
        lastSeq = Long.MIN_VALUE
    }

    private fun poll() {
        val state = runCatching { Native.cursor() }.getOrNull()
        if (state == null || state.size < 5) {
            if (visible) {
                visible = false
                invalidate()
            }
            return
        }
        if (state[0] == lastSeq) return
        lastSeq = state[0]
        x = state[1].toFloat()
        y = state[2].toFloat()
        visible = state[3] != 0L
        shape = shapes.getOrPut(state[4]) { loadShape(state[4]) }
        invalidate()
    }

    private fun loadShape(id: Long): Shape? {
        val data = runCatching { Native.cursorShape(id) }.getOrNull() ?: return null
        if (data.size < 5) return null
        val width = data[0]
        val height = data[1]
        if (width <= 0 || height <= 0 || data.size < 5 + width * height) return null
        val bitmap = Bitmap.createBitmap(data, 5, width, width, height, Bitmap.Config.ARGB_8888)
        return Shape(bitmap, data[2], data[3], (data[4] / 1000f).takeIf { it > 0f } ?: 1f)
    }

    override fun onDraw(canvas: Canvas) {
        val current = shape ?: return
        if (!visible) return
        matrix.reset()
        matrix.postScale(current.scale, current.scale)
        matrix.postTranslate(x - current.hotX * current.scale, y - current.hotY * current.scale)
        canvas.drawBitmap(current.bitmap, matrix, paint)
    }
}
