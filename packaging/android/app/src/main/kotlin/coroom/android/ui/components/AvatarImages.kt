package coroom.android.ui.components

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.graphics.scale
import coroom.android.bridge.BridgeException
import coroom.android.bridge.CoroomRepository
import coroom.android.bridge.avatarPath
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal object AvatarImages {
    private const val MAX_BYTES = 4 * 1024 * 1024

    private val images = object : LruCache<String, ImageBitmap>(MAX_BYTES) {
        override fun sizeOf(key: String, value: ImageBitmap): Int = value.width * value.height * 4
    }

    private val missing = LruCache<String, Boolean>(64)

    private fun key(user: Long, version: Long, sidePx: Int) = "$user-$version-$sidePx"

    fun cached(user: Long, version: Long, sidePx: Int): ImageBitmap? = images.get(key(user, version, sidePx))

    suspend fun load(repository: CoroomRepository, user: Long, version: Long, sidePx: Int): ImageBitmap? {
        val key = key(user, version, sidePx)
        images.get(key)?.let { return it }
        if (missing.get("$user-$version") != null) return null
        val path = try {
            repository.avatarPath(user, version)
        } catch (_: BridgeException) {
            return null
        }
        if (path == null) {
            missing.put("$user-$version", true)
            return null
        }
        val image = withContext(Dispatchers.IO) { decode(path, sidePx) } ?: return null
        images.put(key, image)
        return image
    }

    private fun decode(path: String, sidePx: Int): ImageBitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, bounds)
        val shortSide = min(bounds.outWidth, bounds.outHeight)
        if (shortSide <= 0) return null
        var sample = 1
        while (shortSide / (sample * 2) >= sidePx) sample *= 2
        val decoded = BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = sample })
            ?: return null
        val side = min(decoded.width, decoded.height)
        val square = if (decoded.width == decoded.height) {
            decoded
        } else {
            Bitmap.createBitmap(decoded, (decoded.width - side) / 2, (decoded.height - side) / 2, side, side)
        }
        val scaled = if (side == sidePx) square else square.scale(sidePx, sidePx)
        return scaled.asImageBitmap()
    }
}
