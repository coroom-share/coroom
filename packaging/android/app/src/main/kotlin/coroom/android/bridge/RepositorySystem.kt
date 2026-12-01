package coroom.android.bridge

import kotlinx.coroutines.launch
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.put

fun CoroomRepository.setRoute(gateway: String?, mtu: Int?) {
    if (!ready) return
    scope.launch {
        runCatching {
            call("set_route") {
                put("gateway", gateway)
                put("mtu", mtu)
            }
        }
    }
}

suspend fun CoroomRepository.setTouchConfig(touchSlop: Float, tapTimeoutMs: Int, longPressTimeoutMs: Int, doubleTapTimeoutMs: Int) {
    call("set_touch_config") {
        put("touch_slop", touchSlop)
        put("tap_timeout_ms", tapTimeoutMs)
        put("long_press_timeout_ms", longPressTimeoutMs)
        put("double_tap_timeout_ms", doubleTapTimeoutMs)
    }
}

suspend fun CoroomRepository.setDecoders(decoders: List<DecoderInfo>) {
    call("set_decoders") {
        put("decoders", BridgeJson.encodeToJsonElement(ListSerializer(DecoderInfo.serializer()), decoders))
    }
}

suspend fun CoroomRepository.setRoots(pem: String) {
    call("set_roots") { put("pem", pem) }
}
