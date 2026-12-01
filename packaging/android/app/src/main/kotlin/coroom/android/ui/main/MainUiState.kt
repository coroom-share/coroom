package coroom.android.ui.main

import coroom.android.bridge.Account
import coroom.android.bridge.BridgePad
import coroom.android.bridge.CoroomEvent
import coroom.android.bridge.FriendsList
import coroom.android.bridge.Invitation
import coroom.android.bridge.OwnRoom
import coroom.android.bridge.ReadinessRow
import coroom.android.bridge.UpdateState
import coroom.android.ui.UiText
import coroom.android.platform.Gamepad
import coroom.android.settings.Settings
import kotlinx.coroutines.flow.update

sealed interface MainPhase {
    data object Starting : MainPhase

    data class Failed(val message: String) : MainPhase

    data object Resuming : MainPhase

    data class ResumeFailed(val message: String) : MainPhase

    data class SignedOut(val sessionLost: Boolean = false) : MainPhase

    data object SignedIn : MainPhase
}

data class FriendsUi(
    val loading: Boolean = true,
    val list: FriendsList? = null,
    val error: String? = null,
)

data class MainUiState(
    val phase: MainPhase = MainPhase.Starting,
    val account: Account? = null,
    val serverOnline: Boolean? = null,
    val invitations: List<Invitation> = emptyList(),
    val ownRooms: List<OwnRoom> = emptyList(),
    val friends: FriendsUi = FriendsUi(),
    val pads: List<Gamepad> = emptyList(),
    val bridgePads: List<BridgePad>? = null,
    val settings: Settings = Settings(),
    val askedToJoin: Set<Long> = emptySet(),
    val busy: Boolean = false,
    val nowMs: Long = System.currentTimeMillis(),
    val update: UpdateState? = null,
    val protocolMismatch: CoroomEvent.ProtocolMismatch? = null,
    val pendingInstall: String? = null,
    val joinFailure: JoinFailure? = null,
    val readiness: List<ReadinessRow>? = null,
    val focusDiagnostics: Boolean = false,
)

data class JoinFailure(val code: String, val message: UiText)

data class RoomRequest(
    val code: String,
    val hostName: String?,
    val hostUser: Long? = null,
    val hostAvatar: Long? = null,
)
