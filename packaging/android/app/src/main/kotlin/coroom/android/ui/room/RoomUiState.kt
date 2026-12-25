package coroom.android.ui.room

import coroom.android.bridge.Account
import coroom.android.bridge.ChatMessage
import coroom.android.bridge.CoroomEvent
import coroom.android.bridge.ImageProgress
import coroom.android.bridge.Member
import coroom.android.bridge.OutgoingImage
import coroom.android.bridge.RoomStats
import coroom.android.bridge.TouchMode
import coroom.android.bridge.stats
import coroom.android.platform.NetworkKind
import coroom.android.ui.UiText

enum class JoinStep(val wire: String) {
    Server("server"),
    Path("path"),
    Probe("probe"),
    Keys("keys"),
}

enum class StepState { Pending, Active, Done }

enum class LinkQuality {
    Excellent,
    Good,
    Acceptable,
    Poor,
    ;

    companion object {
        fun parse(level: String): LinkQuality? = when (level.lowercase()) {
            "excellent" -> Excellent
            "good" -> Good
            "acceptable" -> Acceptable
            "poor" -> Poor
            else -> null
        }
    }
}

sealed interface RoomPhase {
    data object Joining : RoomPhase
    data object InRoom : RoomPhase

    data class Failed(val error: String, val wasInRoom: Boolean, val lostConnection: Boolean = false) : RoomPhase
}

enum class Panel { None, Connection, Chat }

data class InputPermissions(val keyboardMouse: Boolean, val gamepadSlot: Int?)

data class PadInfo(
    val slot: Int,
    val pad: String?,
    val connected: Int,
    val raw: Boolean?,
    val host: String?,
    val note: String?,
) {
    val broken: Boolean get() = host == "failed" || host == "paused" || pad == null
}

data class RoomUiState(
    val code: String,
    val hostName: String? = null,
    val hostUser: Long? = null,
    val hostAvatar: Long? = null,
    val self: Account? = null,
    val phase: RoomPhase = RoomPhase.Joining,
    val steps: Map<JoinStep, StepState> = JoinStep.entries.associateWith { StepState.Pending },
    val relayed: Boolean? = null,
    val quality: LinkQuality? = null,
    val rttMs: Double? = null,
    val codec: String? = null,
    val codecDetail: String? = null,
    val safetyNumber: String? = null,
    val members: List<Member> = emptyList(),
    val chat: List<ChatMessage> = emptyList(),
    val chatCount: Long = 0,
    val unreadChat: Boolean = false,
    val chatError: String? = null,
    val outbox: List<OutgoingImage> = emptyList(),
    val failedAfter: Map<Long, Long> = emptyMap(),
    val preparing: Set<Long> = emptySet(),
    val imageProgress: Map<String, ImageProgress> = emptyMap(),
    val viewing: String? = null,
    val reconnecting: CoroomEvent.Reconnecting? = null,
    val troubles: Set<String> = emptySet(),
    val padLostSeq: Int = 0,
    val notice: UiText? = null,
    val noticeSeq: Int = 0,
    val micMuted: Boolean = true,
    val videoOff: Boolean = false,
    val micAvailable: Boolean = false,
    val touchMode: TouchMode = TouchMode.Trackpad,
    val panel: Panel = Panel.None,
    val keyboardVisible: Boolean = false,
    val stats: RoomStats? = null,
    val network: NetworkKind = NetworkKind.Unknown,
    val permissions: InputPermissions? = null,
    val pad: PadInfo? = null,
    val confirmLeave: Boolean = false,
    val overlayShown: Boolean = true,
) {
    val shownRttMs: Double? get() = stats?.rttMs ?: rttMs

    val shownRelayed: Boolean? get() = stats?.relayed ?: relayed

    val overlayPinned: Boolean
        get() = panel != Panel.None || confirmLeave || keyboardVisible || reconnecting != null || videoOff

    val overlayVisible: Boolean get() = overlayShown || overlayPinned
}

internal fun RoomUiState.joining(): RoomUiState = copy(
    phase = RoomPhase.Joining,
    steps = JoinStep.entries.associateWith { StepState.Pending },
    reconnecting = null,
    troubles = emptySet(),
    stats = null,
    permissions = null,
    pad = null,
    padLostSeq = 0,
    notice = null,
    chatError = null,
    videoOff = false,
    keyboardVisible = false,
).withoutImages()

const val OVERLAY_HIDE_MS = 2_500L

sealed interface RoomCommand {
    data object Finish : RoomCommand
    data object RequestMic : RoomCommand

    data class ShareLog(val paths: List<String>) : RoomCommand

    data class JoinFailed(val code: String, val error: String) : RoomCommand
}

internal const val MAX_CHAT = 200

internal const val STATS_PERIOD_MS = 1_000L
