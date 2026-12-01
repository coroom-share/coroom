package coroom.android.ui.room

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import coroom.android.Native

@SuppressLint("ViewConstructor")
class VideoView(context: Context) : FrameLayout(context) {
    internal val surface = SurfaceView(context)
    internal val cursor = CursorView(context)
    val keyCapture = KeyCaptureView(context)

    var inputEnabled = false

    var mouseAllowed = false
        set(value) {
            val was = field
            field = value
            if (was && !value) releaseMouse()
        }

    internal var mouseButtons = 0

    internal var padPointer = -1
    internal var padX = 0f
    internal var padY = 0f

    internal val handler = Handler(Looper.getMainLooper())
    internal val tickToken = Any()

    init {
        setBackgroundColor(android.graphics.Color.BLACK)
        val fill = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        addView(surface, fill)
        addView(cursor, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        addView(keyCapture, LayoutParams(1, 1))
        surface.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) = Unit

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                Native.setSurface(holder.surface, width, height)
            }

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                Native.setSurface(null, 0, 0)
            }
        })

        isFocusable = true
        isFocusableInTouchMode = true
        setDefaultFocusHighlightEnabled(false)
        setOnCapturedPointerListener { _, event -> onCapturedPointer(event) }
        keyCapture.setOnCapturedPointerListener { _, event -> onCapturedPointer(event) }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val used = onVideoTouch(event)
        if (used && event.actionMasked == MotionEvent.ACTION_UP && event.isFromSource(InputDevice.SOURCE_TOUCHSCREEN)) {
            performClick()
        }
        return used || super.onTouchEvent(event)
    }

    internal fun onVideoTouch(event: MotionEvent): Boolean {
        if (inputEnabled && event.isFromSource(InputDevice.SOURCE_MOUSE)) {
            if (event.actionMasked == MotionEvent.ACTION_DOWN) requestMouseCapture(event)
            return true
        }
        if (!inputEnabled || !event.isFromSource(InputDevice.SOURCE_TOUCHSCREEN)) return false
        val count = event.pointerCount
        val ids = IntArray(count) { event.getPointerId(it) }
        val xs = FloatArray(count) { event.getX(it) }
        val ys = FloatArray(count) { event.getY(it) }
        val masked = event.actionMasked
        val actionPointer = if (masked == MotionEvent.ACTION_POINTER_DOWN || masked == MotionEvent.ACTION_POINTER_UP) {
            event.getPointerId(event.actionIndex)
        } else {
            -1
        }
        schedule(Native.touch(masked, actionPointer, ids, xs, ys, event.eventTime))
        return true
    }

    internal fun schedule(deadline: Long) {
        handler.removeCallbacksAndMessages(tickToken)
        if (deadline < 0) return
        handler.postAtTime({ schedule(Native.touchTick(SystemClock.uptimeMillis())) }, tickToken, deadline)
    }

    override fun performClick(): Boolean = super.performClick()

    override fun onPointerCaptureChange(hasCapture: Boolean) {
        super.onPointerCaptureChange(hasCapture)
        if (!hasCapture) forgetMouse()
    }

    fun releaseMouse() {
        if (hasPointerCapture()) releasePointerCapture()
        forgetMouse()
    }

    fun startCursor() = cursor.start()

    fun stopCursor() = cursor.stop()

    fun release() {
        handler.removeCallbacksAndMessages(tickToken)
        cursor.stop()
        releaseMouse()
    }

    fun showKeyboard(show: Boolean) {
        val imm = context.getSystemService(InputMethodManager::class.java)
        if (show) {
            keyCapture.requestFocus()
            imm.showSoftInput(keyCapture, 0)
        } else {
            imm.hideSoftInputFromWindow(keyCapture.windowToken, 0)
            keyCapture.clearFocus()
            if (hasPointerCapture()) requestFocus()
        }
    }
}
