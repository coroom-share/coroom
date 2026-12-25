package coroom.android.ui.room

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import coroom.android.bridge.ChatImage
import coroom.android.bridge.ChatMessage
import coroom.android.bridge.ImagePreview
import coroom.android.bridge.ImageProgress
import coroom.android.bridge.ImageState
import coroom.android.bridge.Member
import coroom.android.bridge.OutgoingImage
import coroom.android.bridge.RoomStats
import coroom.android.ui.text
import coroom.android.ui.theme.CoroomTheme

@Preview(name = "Room", widthDp = 844, heightDp = 390)
@Composable
private fun RoomOverlayPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.tertiaryContainer)) {
            RoomOverlay(PreviewRoom.state, PreviewRoom.actions)
        }
    }
}

@Preview(name = "Room: hidden bar", widthDp = 844, heightDp = 390)
@Composable
private fun RoomOverlayHiddenPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.tertiaryContainer)) {
            RoomOverlay(PreviewRoom.state.copy(overlayShown = false), PreviewRoom.actions)
        }
    }
}

@Preview(name = "Room: video off", widthDp = 844, heightDp = 390)
@Composable
private fun RoomVideoOffPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.tertiaryContainer)) {
            RoomOverlay(PreviewRoom.state.copy(videoOff = true), PreviewRoom.actions)
        }
    }
}

@Preview(name = "Room: connection and quality", widthDp = 844, heightDp = 390)
@Composable
private fun RoomConnectionPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.tertiaryContainer)) {
            RoomOverlay(PreviewRoom.state.copy(panel = Panel.Connection), PreviewRoom.actions)
        }
    }
}

@Preview(name = "Room: chat", widthDp = 844, heightDp = 390)
@Composable
private fun RoomChatPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.tertiaryContainer)) {
            RoomOverlay(PreviewRoom.state.copy(panel = Panel.Chat, unreadChat = false), PreviewRoom.actions)
        }
    }
}

@Preview(name = "Room: chat images", widthDp = 844, heightDp = 390)
@Composable
private fun RoomChatImagesPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.tertiaryContainer)) {
            RoomOverlay(PreviewRoom.withImages, PreviewRoom.actions)
        }
    }
}

@Preview(name = "Room: an image open", widthDp = 844, heightDp = 390)
@Composable
private fun RoomImageViewerPreview() {
    CoroomTheme(darkTheme = true, dynamicColor = false) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.tertiaryContainer)) {
            RoomOverlay(PreviewRoom.withImages.copy(viewing = "route"), PreviewRoom.actions)
        }
    }
}

internal object PreviewRoom {
    val state = RoomUiState(
        code = "K7Q2MZ",
        hostName = "Bea",
        phase = RoomPhase.InRoom,
        relayed = false,
        quality = LinkQuality.Excellent,
        rttMs = 14.0,
        codec = "AV1",
        codecDetail = "Hardware AV1, low latency",
        safetyNumber = "12345 67890 13579 24680",
        members = listOf(
            Member(guest = 0, user = 2, name = "Bea"),
            Member(guest = 1, user = 3, name = "Carla"),
            Member(guest = 2, user = 1, name = "Ana", you = true),
        ),
        chat = listOf(
            ChatMessage(guest = 0, name = "Bea", text = "Shall we try level 3?"),
            ChatMessage(guest = 1, name = "Carla", text = "Sure, I will take controller 2"),
            ChatMessage(guest = 2, name = "Ana", text = "Ready, joining", own = true),
        ),
        unreadChat = true,
        micMuted = false,
        micAvailable = true,
        stats = RoomStats(
            rttMs = 14.0,
            lossPercent = 0.1,
            relayed = false,
            fps = 60.0,
            kbps = 21_400.0,
            targetKbps = 25_000.0,
            latencyMs = 31.0,
            latencyP95Ms = 44.0,
        ),
        permissions = InputPermissions(keyboardMouse = false, gamepadSlot = 1),
        noticeSeq = 1,
    )
    private fun image(id: String, state: ImageState) = ChatImage(
        id = id,
        format = "png",
        width = 1200,
        height = 800,
        preview = ImagePreview(2, 2, intArrayOf(0xFF7FB4B8.toInt(), 0xFF5D8F95.toInt(), 0xFFE8D5AA.toInt(), 0xFF6F8F4E.toInt())),
        progress = ImageProgress(state, done = 64, total = 100),
    )

    val withImages = state.copy(
        panel = Panel.Chat,
        unreadChat = false,
        chat = listOf(ChatMessage(guest = 0, name = "Bea", text = "Look at the route", image = image("route", ImageState.Ready))),
        chatCount = 1,
        outbox = listOf(
            OutgoingImage(key = 1, image = image("sending", ImageState.Sending)),
            OutgoingImage(key = 2, image = image("waiting", ImageState.Tray)),
        ),
        preparing = setOf(3),
    )

    val actions = RoomActions({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, ChatActions(mutableStateOf(""), {}, {}, {}, {}, {}, {}, {}))
}
