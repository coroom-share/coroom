package coroom.android.ui.room

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import coroom.android.Native
import coroom.android.container
import coroom.android.platform.LogShare
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

class RoomActivity : ComponentActivity() {
    private val room: RoomViewModel by viewModels {
        viewModelFactory {
            initializer {
                RoomViewModel(
                    container,
                    intent.getStringExtra(EXTRA_CODE).orEmpty(),
                    intent.getStringExtra(EXTRA_HOST_NAME),
                    hostUser = longExtra(EXTRA_HOST_USER),
                    hostAvatar = longExtra(EXTRA_HOST_AVATAR),
                )
            }
        }
    }

    private fun longExtra(name: String): Long? = if (intent.hasExtra(name)) intent.getLongExtra(name, 0L) else null

    private lateinit var video: VideoView

    private var micForJoin = true

    private val micPermission = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (micForJoin) {
            lifecycleScope.launch { startJoin(granted) }
        } else {
            room.micPermissionResult(granted)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        prepareRoomWindow()
        video = VideoView(this)

        setContent {
            RoomContent(room, video)
        }

        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.CREATED) {
                room.commands.collect { command ->
                    when (command) {
                        RoomCommand.Finish -> finish()
                        RoomCommand.RequestMic -> {
                            micForJoin = false
                            micPermission.launch(Manifest.permission.RECORD_AUDIO)
                        }
                        is RoomCommand.ShareLog -> shareLog(command.paths)
                        is RoomCommand.JoinFailed -> finishWithJoinFailure(command.code, command.error)
                    }
                }
            }
        }

        if (!room.started) {
            lifecycleScope.launch {
                val joinMuted = container.settings.settings.first().joinMuted
                when {
                    hasMicPermission() -> startJoin(true)
                    joinMuted -> startJoin(false)
                    else -> {
                        micForJoin = true
                        micPermission.launch(Manifest.permission.RECORD_AUDIO)
                    }
                }
            }
        }
    }

    private suspend fun startJoin(mic: Boolean) {
        val joinMuted = container.settings.settings.first().joinMuted
        room.start(mic = mic, joinMuted = joinMuted)
    }

    private fun shareLog(paths: List<String>) {
        val chooser = LogShare.chooser(this, paths)
        val shown = chooser != null && runCatching { startActivity(chooser) }.isSuccess
        if (!shown) room.logShareFailed(empty = chooser == null)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars() else video.releaseMouse()
    }

    override fun onResume() {
        super.onResume()
        video.startCursor()
    }

    override fun onPause() {
        video.stopCursor()
        video.releaseMouse()
        super.onPause()
    }

    override fun onDestroy() {
        video.release()
        super.onDestroy()
    }

    private val inRoom: Boolean get() = room.state.value.phase == RoomPhase.InRoom

    private val keyboardToGame: Boolean get() = room.state.value.panel != Panel.Chat

    @SuppressLint("RestrictedApi")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (inRoom && event.keyCode !in SYSTEM_KEYS) {
            if (fromMouse(event) && mouseKeyIsButton(event.keyCode)) return true
            val fromPad = event.isFromSource(InputDevice.SOURCE_GAMEPAD) || event.isFromSource(InputDevice.SOURCE_JOYSTICK)
            val systemBack = event.keyCode == KeyEvent.KEYCODE_BACK && !fromPad
            if (!systemBack && (fromPad || keyboardToGame)) {
                val down = event.action == KeyEvent.ACTION_DOWN
                if (event.action == KeyEvent.ACTION_DOWN || event.action == KeyEvent.ACTION_UP) {
                    if (down && event.repeatCount > 0) return true
                    val used = runCatching {
                        Native.key(event.deviceId, event.keyCode, event.scanCode, down, fromPad, event.eventTime)
                    }.getOrDefault(false)
                    if (used) return true
                    if (down && !fromPad && sendChar(event.unicodeChar)) return true
                } else {
                    val text = multipleCharacters(event)
                    if (!text.isNullOrEmpty() && runCatching { Native.text(text) }.getOrDefault(false)) return true
                }
            }
        }
        return super.dispatchKeyEvent(event)
    }

    private fun mouseKeyIsButton(keyCode: Int): Boolean =
        keyCode == KeyEvent.KEYCODE_FORWARD || keyCode == KeyEvent.KEYCODE_BACK && room.state.value.panel == Panel.None

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        if (inRoom && event.isFromSource(InputDevice.SOURCE_JOYSTICK) && event.actionMasked == MotionEvent.ACTION_MOVE) {
            val axes = FloatArray(AXIS_COUNT) { event.getAxisValue(it) }
            val used = runCatching { Native.padMotion(event.deviceId, axes, event.eventTime) }.getOrDefault(false)
            if (used) return true
        }
        return super.dispatchGenericMotionEvent(event)
    }

    companion object {
        private const val EXTRA_CODE = "coroom.android.extra.ROOM_CODE"
        private const val EXTRA_HOST_NAME = "coroom.android.extra.ROOM_HOST"
        private const val EXTRA_HOST_USER = "coroom.android.extra.ROOM_HOST_USER"
        private const val EXTRA_HOST_AVATAR = "coroom.android.extra.ROOM_HOST_AVATAR"
        private const val AXIS_COUNT = 48

        fun intent(
            context: Context,
            code: String,
            hostName: String?,
            hostUser: Long? = null,
            hostAvatar: Long? = null,
        ): Intent {
            val intent = Intent(context, RoomActivity::class.java)
                .putExtra(EXTRA_CODE, code)
                .putExtra(EXTRA_HOST_NAME, hostName)
            if (hostUser != null) intent.putExtra(EXTRA_HOST_USER, hostUser)
            if (hostAvatar != null) intent.putExtra(EXTRA_HOST_AVATAR, hostAvatar)
            return intent
        }
    }
}
