package coroom.android.bridge

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put

data class ReadinessRow(val check: String, val failure: String?)

suspend fun CoroomRepository.guestReadiness(unreadableControllers: Int): List<ReadinessRow> {
    val rows = call("guest_readiness") { put("unreadable_controllers", unreadableControllers) } as? JsonArray
    return rows.orEmpty().mapNotNull { row ->
        val fields = row as? JsonObject ?: return@mapNotNull null
        val check = (fields["check"] as? JsonPrimitive)?.contentOrNull ?: return@mapNotNull null
        ReadinessRow(check, sentences.text(fields["failure"]))
    }
}
