package coroom.android.bridge

import android.content.Context
import android.util.Log
import coroom.android.Native
import coroom.android.R
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject

class BridgeException(message: String, val code: String? = null) : Exception(message)

data class Invitation(
    val fromUser: Long,
    val fromName: String,
    val code: String,
    val receivedAtMs: Long,
)

class CoroomRepository(
    internal val context: Context,
    internal val scope: CoroutineScope,
) {
    @Volatile
    internal var ready = false

    internal val sentences = Sentences(context)

    internal val _events = MutableSharedFlow<CoroomEvent>(extraBufferCapacity = 512)

    val events: SharedFlow<CoroomEvent> = _events.asSharedFlow()

    internal val _account = MutableStateFlow<Account?>(null)

    val account: StateFlow<Account?> = _account.asStateFlow()

    internal val _serverStatus = MutableStateFlow<CoroomEvent.ServerStatus?>(null)

    val serverStatus: StateFlow<CoroomEvent.ServerStatus?> = _serverStatus.asStateFlow()

    internal val _invitations = MutableStateFlow<List<Invitation>>(emptyList())

    val invitations: StateFlow<List<Invitation>> = _invitations.asStateFlow()

    internal val _ownRooms = MutableStateFlow<List<OwnRoom>>(emptyList())

    val ownRooms: StateFlow<List<OwnRoom>> = _ownRooms.asStateFlow()

    internal val _inRoom = MutableStateFlow(false)

    val inRoom: StateFlow<Boolean> = _inRoom.asStateFlow()

    internal val _avatarRetry = MutableStateFlow(0)

    val avatarRetry: StateFlow<Int> = _avatarRetry.asStateFlow()

    internal val _update = MutableStateFlow<UpdateState?>(null)

    val update: StateFlow<UpdateState?> = _update.asStateFlow()

    internal val _protocolMismatch = MutableStateFlow<CoroomEvent.ProtocolMismatch?>(null)

    val protocolMismatch: StateFlow<CoroomEvent.ProtocolMismatch?> = _protocolMismatch.asStateFlow()

    internal val _pendingInstall = MutableStateFlow<String?>(null)

    val pendingInstall: StateFlow<String?> = _pendingInstall.asStateFlow()

    internal val roomMutex = Mutex()

    internal val imagePermits = Semaphore(2)

    internal val lobbyMutex = Mutex()
    internal var lobbyServer: String? = null

    internal fun markReady() {
        ready = true
    }

    fun retryAvatars() {
        _avatarRetry.update { it + 1 }
    }

    fun dismissInvitation(code: String) {
        _invitations.update { list -> list.filterNot { it.code == code } }
    }

    fun setInRoom(inRoom: Boolean) {
        _inRoom.value = inRoom
    }

    internal val _installErrors = MutableSharedFlow<String?>(extraBufferCapacity = 4)

    val installErrors: SharedFlow<String?> = _installErrors.asSharedFlow()

    internal suspend fun call(method: String, args: JsonObjectBuilder.() -> Unit = {}): JsonElement {
        val request = buildJsonObject(args).toString()
        return answered(method) { Native.call(method, request) }
    }

    internal suspend fun answered(method: String, native: () -> String): JsonElement {
        if (!ready) throw BridgeException(context.getString(R.string.error_bridge_not_ready))
        return withContext(Dispatchers.IO) {
            val answer = try {
                native()
            } catch (error: Throwable) {
                Log.w(LOG_TAG, "native call $method failed", error)
                throw BridgeException(context.getString(R.string.error_bridge_call))
            }
            val json = try {
                BridgeJson.parseToJsonElement(answer).jsonObject
            } catch (_: IllegalArgumentException) {
                throw BridgeException(context.getString(R.string.error_bridge_answer))
            }
            json["error"]?.let { error ->
                val message = sentences.text(error) ?: context.getString(R.string.error_bridge_answer)
                throw BridgeException(message, (json["code"] as? JsonPrimitive)?.contentOrNull)
            }
            json["ok"] ?: JsonNull
        }
    }

    internal suspend fun <T> callAs(
        method: String,
        serializer: KSerializer<T>,
        args: JsonObjectBuilder.() -> Unit = {},
    ): T {
        return decode(call(method, args), serializer)
    }

    internal fun <T> decode(ok: JsonElement, serializer: KSerializer<T>): T {
        return try {
            BridgeJson.decodeFromJsonElement(serializer, if (ok is JsonObject) sentences.localized(ok) else ok)
        } catch (_: SerializationException) {
            throw BridgeException(context.getString(R.string.error_bridge_answer))
        } catch (_: IllegalArgumentException) {
            throw BridgeException(context.getString(R.string.error_bridge_answer))
        }
    }

    internal suspend fun callText(method: String, args: JsonObjectBuilder.() -> Unit = {}): String =
        sentences.text(call(method, args)).orEmpty()
}
