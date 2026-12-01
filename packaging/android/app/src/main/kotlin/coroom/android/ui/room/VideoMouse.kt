package coroom.android.ui.room

import android.view.InputDevice
import android.view.MotionEvent
import coroom.android.Native

internal fun VideoView.requestMouseCapture(event: MotionEvent) {
    if (!mouseAllowed || hasPointerCapture()) return
    if (!hasFocus() && !requestFocus()) return
    mouseButtons = event.buttonState and MOUSE_BUTTONS
    padPointer = -1
    requestPointerCapture()
}

internal fun VideoView.onCapturedPointer(event: MotionEvent): Boolean {
    if (!mouseAllowed) {
        releaseMouse()
        return true
    }
    when {
        event.isFromSource(InputDevice.SOURCE_MOUSE_RELATIVE) -> relativeMotion(event)
        event.isFromSource(InputDevice.SOURCE_TOUCHPAD) -> touchpadMotion(event)
    }
    syncButtons(event)
    if (event.actionMasked == MotionEvent.ACTION_SCROLL) {
        val h = event.getAxisValue(MotionEvent.AXIS_HSCROLL)
        val v = event.getAxisValue(MotionEvent.AXIS_VSCROLL)
        if (h != 0f || v != 0f) runCatching { Native.mouseWheel(h, v) }
    }
    return true
}

internal fun VideoView.relativeMotion(event: MotionEvent) {
    val masked = event.actionMasked
    if (masked != MotionEvent.ACTION_MOVE && masked != MotionEvent.ACTION_HOVER_MOVE) return
    var dx = event.x
    var dy = event.y
    for (i in 0 until event.historySize) {
        dx += event.getHistoricalX(i)
        dy += event.getHistoricalY(i)
    }
    if (dx != 0f || dy != 0f) runCatching { Native.mouseMove(dx, dy) }
}

internal fun VideoView.touchpadMotion(event: MotionEvent) {
    when (event.actionMasked) {
        MotionEvent.ACTION_DOWN -> trackPadPointer(event, 0)
        MotionEvent.ACTION_POINTER_UP -> if (event.getPointerId(event.actionIndex) == padPointer) {
            trackPadPointer(event, if (event.actionIndex == 0) 1 else 0)
        }
        MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> padPointer = -1
        MotionEvent.ACTION_MOVE -> {
            val index = event.findPointerIndex(padPointer)
            if (index < 0) {
                trackPadPointer(event, 0)
                return
            }
            var dx = 0f
            var dy = 0f
            var lastX = padX
            var lastY = padY
            for (i in 0 until event.historySize) {
                val x = event.getHistoricalX(index, i)
                val y = event.getHistoricalY(index, i)
                dx += x - lastX
                dy += y - lastY
                lastX = x
                lastY = y
            }
            padX = event.getX(index)
            padY = event.getY(index)
            dx += padX - lastX
            dy += padY - lastY
            val scaleX = touchpadScale(event, MotionEvent.AXIS_X)
            val scaleY = touchpadScale(event, MotionEvent.AXIS_Y)
            if (dx != 0f || dy != 0f) runCatching { Native.mouseMove(dx * scaleX, dy * scaleY) }
        }
    }
}

internal fun VideoView.trackPadPointer(event: MotionEvent, index: Int) {
    if (index >= event.pointerCount) {
        padPointer = -1
        return
    }
    padPointer = event.getPointerId(index)
    padX = event.getX(index)
    padY = event.getY(index)
}

internal fun VideoView.touchpadScale(event: MotionEvent, axis: Int): Float {
    val resolution = event.device?.getMotionRange(axis, InputDevice.SOURCE_TOUCHPAD)?.resolution ?: 0f
    return if (resolution > 0f) TOUCHPAD_COUNTS_PER_MM / resolution else 1f
}

internal fun VideoView.syncButtons(event: MotionEvent) {
    val now = when (event.actionMasked) {
        MotionEvent.ACTION_BUTTON_PRESS -> mouseButtons or event.actionButton
        MotionEvent.ACTION_BUTTON_RELEASE -> mouseButtons and event.actionButton.inv()
        else -> event.buttonState
    } and MOUSE_BUTTONS
    val changed = now xor mouseButtons
    mouseButtons = now
    if (changed == 0) return
    for (button in MOUSE_BUTTON_LIST) {
        if (changed and button != 0) runCatching { Native.mouseButton(button, now and button != 0) }
    }
}

internal fun VideoView.forgetMouse() {
    mouseButtons = 0
    padPointer = -1
    runCatching { Native.mouseRelease() }
}

private val MOUSE_BUTTON_LIST = intArrayOf(
    MotionEvent.BUTTON_PRIMARY,
    MotionEvent.BUTTON_SECONDARY,
    MotionEvent.BUTTON_TERTIARY,
    MotionEvent.BUTTON_BACK,
    MotionEvent.BUTTON_FORWARD,
)
private val MOUSE_BUTTONS = MOUSE_BUTTON_LIST.fold(0) { all, button -> all or button }

private const val TOUCHPAD_COUNTS_PER_MM = 16f
