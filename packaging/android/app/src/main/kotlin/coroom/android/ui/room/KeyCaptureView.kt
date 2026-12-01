package coroom.android.ui.room

import android.content.Context
import android.os.SystemClock
import android.text.InputType
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import coroom.android.Native

class KeyCaptureView(context: Context) : View(context) {
    init {
        isFocusable = true
        isFocusableInTouchMode = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    override fun onCheckIsTextEditor(): Boolean = true

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection {
        outAttrs.inputType = InputType.TYPE_NULL
        outAttrs.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_FLAG_NO_EXTRACT_UI or
            EditorInfo.IME_ACTION_NONE
        return object : BaseInputConnection(this, false) {
            private val keyMap = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD)

            override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean {
                sendText(text?.toString().orEmpty())
                return true
            }

            private fun sendText(text: String) {
                val pending = StringBuilder()
                var i = 0
                while (i < text.length) {
                    val codePoint = text.codePointAt(i)
                    val events = if (codePoint.asKey()) keyMap.getEvents(charArrayOf(text[i])) else null
                    if (events != null) {
                        flushText(pending)
                        events.forEach(::sendKey)
                    } else {
                        pending.appendCodePoint(codePoint)
                    }
                    i += Character.charCount(codePoint)
                }
                flushText(pending)
            }

            private fun Int.asKey(): Boolean =
                this in 'a'.code..'z'.code || this in 'A'.code..'Z'.code || this in '0'.code..'9'.code ||
                    this == ' '.code || this == '\n'.code || this == '\t'.code

            private fun flushText(pending: StringBuilder) {
                if (pending.isEmpty()) return
                val text = pending.toString()
                pending.setLength(0)
                runCatching { Native.text(text) }
            }

            override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
                repeat(beforeLength.coerceIn(0, 64)) {
                    val now = SystemClock.uptimeMillis()
                    sendKey(KeyEvent(now, now, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_DEL, 0))
                    sendKey(KeyEvent(now, now, KeyEvent.ACTION_UP, KeyEvent.KEYCODE_DEL, 0))
                }
                return true
            }

            private fun sendKey(event: KeyEvent) {
                if (event.action != KeyEvent.ACTION_DOWN && event.action != KeyEvent.ACTION_UP) return
                runCatching {
                    Native.key(
                        KeyCharacterMap.VIRTUAL_KEYBOARD,
                        event.keyCode,
                        event.scanCode,
                        event.action == KeyEvent.ACTION_DOWN,
                        false,
                        event.eventTime,
                    )
                }
            }
        }
    }
}
