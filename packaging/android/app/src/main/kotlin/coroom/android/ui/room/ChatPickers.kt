package coroom.android.ui.room

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import coroom.android.bridge.TRAY_MAX
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

private object CreateImage : ActivityResultContract<ShownImage, Uri?>() {
    override fun createIntent(context: Context, input: ShownImage): Intent =
        Intent(Intent.ACTION_CREATE_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(input.image.mime)
            .putExtra(Intent.EXTRA_TITLE, input.fileName())

    override fun parseResult(resultCode: Int, intent: Intent?): Uri? =
        intent?.data.takeIf { resultCode == Activity.RESULT_OK }
}

private fun ShownImage.fileName(): String {
    val time = Instant.ofEpochMilli(message.atUnixMs).atZone(ZoneId.systemDefault())
    return "coroom-${FILE_TIME.format(time)}.${image.extension}"
}

private val IMAGES = PickVisualMediaRequest(ImageOnly, maxItems = TRAY_MAX, isOrderedSelection = true)

private val FILE_TIME = DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss", Locale.ROOT)

@Composable
internal fun rememberChatActions(room: RoomViewModel): ChatActions {
    var saving by rememberSaveable { mutableStateOf<String?>(null) }
    val picker = rememberLauncherForActivityResult(PickMultipleVisualMedia(TRAY_MAX), room::attach)
    val saver = rememberLauncherForActivityResult(CreateImage) { target ->
        val id = saving
        if (id != null && target != null) room.saveImage(id, target)
    }
    return remember(room, picker, saver) {
        ChatActions(
            draft = room.draft,
            onSend = room::sendChat,
            onAttach = {
                if (room.canAttach()) runCatching { picker.launch(IMAGES) }.onFailure { room.pickerMissing() }
            },
            onRemove = room::removeImage,
            onRetry = room::retryImage,
            onFetch = room::fetchImage,
            onView = room::viewImage,
            onSave = { shown ->
                saving = shown.image.id
                runCatching { saver.launch(shown) }.onFailure { room.pickerMissing() }
            },
        )
    }
}
