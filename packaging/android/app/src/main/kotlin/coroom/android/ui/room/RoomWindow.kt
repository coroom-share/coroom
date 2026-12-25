package coroom.android.ui.room

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.view.InputDevice
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.WindowManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coroom.android.Native
import coroom.android.ui.theme.CoroomTheme

internal fun Activity.prepareRoomWindow() {
    window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    window.attributes = window.attributes.apply {
        layoutInDisplayCutoutMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        } else {
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
    }
    hideSystemBars()
}

internal fun Activity.hideSystemBars() {
    WindowCompat.getInsetsController(window, window.decorView).apply {
        systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        hide(WindowInsetsCompat.Type.systemBars())
    }
}

internal fun Context.hasMicPermission(): Boolean =
    ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

internal fun fromMouse(event: KeyEvent): Boolean =
    event.isFromSource(InputDevice.SOURCE_MOUSE) || event.isFromSource(InputDevice.SOURCE_MOUSE_RELATIVE)

internal fun sendChar(unicodeChar: Int): Boolean {
    if (unicodeChar == 0 || unicodeChar and KeyCharacterMap.COMBINING_ACCENT != 0) return false
    if (!Character.isValidCodePoint(unicodeChar) || Character.isISOControl(unicodeChar)) return false
    return runCatching { Native.text(String(Character.toChars(unicodeChar))) }.getOrDefault(false)
}

@Composable
internal fun RoomContent(room: RoomViewModel, video: VideoView) {
    CoroomTheme(darkTheme = true) {
        val state by room.state.collectAsStateWithLifecycle()
        val chat = rememberChatActions(room)
        SideEffect {
            video.inputEnabled = state.phase == RoomPhase.InRoom
            video.mouseAllowed = state.phase == RoomPhase.InRoom && state.panel == Panel.None &&
                !state.confirmLeave && state.permissions?.keyboardMouse != false
        }
        RoomScreen(
            state = state,
            video = video,
            actions = RoomActions(
                onToggleMic = room::toggleMic,
                onToggleKeyboard = { room.setKeyboardVisible(!room.state.value.keyboardVisible) },
                onCycleTouchMode = room::cycleTouchMode,
                onTogglePanel = room::togglePanel,
                onClosePanel = room::closePanel,
                onAskLeave = room::askLeave,
                onLeave = room::leave,
                onClearNotice = room::clearNotice,
                onRevealOverlay = room::revealOverlay,
                onShareLog = room::shareLog,
                chat = chat,
                onToggleVideo = room::toggleVideo,
            ),
            onCancelJoin = room::leave,
            onRetry = room::retry,
            onClose = room::close,
        )
    }
}

@Suppress("DEPRECATION")
internal fun multipleCharacters(event: KeyEvent): String? =
    if (event.action == KeyEvent.ACTION_MULTIPLE && event.keyCode == KeyEvent.KEYCODE_UNKNOWN) event.characters else null

internal val SYSTEM_KEYS = setOf(
    KeyEvent.KEYCODE_VOLUME_UP,
    KeyEvent.KEYCODE_VOLUME_DOWN,
    KeyEvent.KEYCODE_VOLUME_MUTE,
    KeyEvent.KEYCODE_POWER,
    KeyEvent.KEYCODE_HOME,
    KeyEvent.KEYCODE_APP_SWITCH,
    KeyEvent.KEYCODE_ASSIST,
    KeyEvent.KEYCODE_VOICE_ASSIST,
    KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE,
)
