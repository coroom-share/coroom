package coroom.android.ui.components

import android.graphics.Bitmap
import android.os.SystemClock
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.IntSize
import androidx.core.graphics.createBitmap
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import coroom.android.bridge.ChatImage
import coroom.android.bridge.ImagePreview
import coroom.android.bridge.ImageReel
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

@Composable
internal fun Picture(
    image: ChatImage,
    side: Int,
    decoded: Boolean,
    playing: Boolean,
    contentScale: ContentScale,
    modifier: Modifier = Modifier,
    alpha: Float = 1f,
    onBroken: () -> Unit = {},
) {
    val blurred = remember(image.id) { image.preview.bitmap() }
    val still = rememberStill(image.id, side, decoded, onBroken)
    val frame = rememberFrames(image.id, side, decoded && playing && image.animated)
    val bitmap = frame ?: still ?: blurred ?: return
    val painter = remember(bitmap) { PicturePainter(bitmap, Size(image.width.toFloat(), image.height.toFloat())) }
    Image(painter, contentDescription = null, modifier = modifier, contentScale = contentScale, alpha = alpha)
}

private class PicturePainter(private val bitmap: ImageBitmap, override val intrinsicSize: Size) : Painter() {
    override fun DrawScope.onDraw() {
        drawImage(bitmap, dstSize = IntSize(size.width.roundToInt(), size.height.roundToInt()))
    }
}

@Composable
private fun rememberStill(id: String, side: Int, decoded: Boolean, onBroken: () -> Unit): ImageBitmap? {
    var still by remember(id, side) { mutableStateOf(Stills.cached(id, side)) }
    LaunchedEffect(id, side, decoded) {
        if (!decoded || still != null) return@LaunchedEffect
        still = Stills.load(id, side)
        if (still == null) onBroken()
    }
    return still
}

@Composable
private fun rememberFrames(id: String, side: Int, playing: Boolean): ImageBitmap? {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var frame by remember(id, side) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(id, side, playing) {
        if (playing) lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { play(id, side) { frame = it } }
    }
    return frame
}

private suspend fun play(id: String, side: Int, show: (ImageBitmap) -> Unit) = withContext(Dispatchers.Default) {
    ImageReel.open(id, side, moving = true)?.use { reel ->
        val bitmaps = List(2) { createBitmap(reel.width, reel.height) }
        var turn = 0
        var due = SystemClock.uptimeMillis()
        while (true) {
            val lasts = reel.next() ?: break
            delay((due - SystemClock.uptimeMillis()).coerceAtLeast(REST_MS))
            val bitmap = bitmaps[turn]
            reel.copyTo(bitmap)
            show(bitmap.asImageBitmap())
            due = SystemClock.uptimeMillis() + lasts
            turn = 1 - turn
        }
    }
}

private const val REST_MS = 5L

private fun ImagePreview.bitmap(): ImageBitmap? =
    if (argb.isEmpty() || argb.size != width * height) {
        null
    } else {
        Bitmap.createBitmap(argb, width, height, Bitmap.Config.ARGB_8888).asImageBitmap()
    }

internal fun forgetPictures() = Stills.clear()

private object Stills {
    private const val MAX_BYTES = 24 * 1024 * 1024
    private const val MAX_KEPT = MAX_BYTES / 8

    private val images = object : LruCache<String, ImageBitmap>(MAX_BYTES) {
        override fun sizeOf(key: String, value: ImageBitmap): Int = value.width * value.height * 4
    }

    private fun key(id: String, side: Int) = "$id-$side"

    fun cached(id: String, side: Int): ImageBitmap? = images.get(key(id, side))

    fun clear() = images.evictAll()

    suspend fun load(id: String, side: Int): ImageBitmap? = withContext(Dispatchers.Default) {
        val bitmap = runCatching {
            ImageReel.open(id, side, moving = false)?.use { reel ->
                createBitmap(reel.width, reel.height).takeIf { reel.next() != null }?.also(reel::copyTo)
            }
        }.getOrNull()
        bitmap?.asImageBitmap()?.also { if (bitmap.byteCount <= MAX_KEPT) images.put(key(id, side), it) }
    }
}
