package coroom.android.bridge

import android.content.Context
import coroom.android.R
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.longOrNull

internal const val LOG_TAG = "Coroom"

class Sentences(private val context: Context) {
    fun text(element: JsonElement?): String? = when (element) {
        null, JsonNull -> null
        is JsonObject -> resolve(element)
        is JsonPrimitive -> element.contentOrNull
        is JsonArray -> null
    }

    fun localized(json: JsonObject): JsonObject = JsonObject(
        json.mapValues { (key, value) ->
            when {
                key in SAID && value is JsonObject -> JsonPrimitive(resolve(value))
                key in LISTS && value is JsonArray -> JsonArray(value.map { if (it is JsonObject) localized(it) else it })
                else -> value
            }
        },
    )

    private fun resolve(sentence: JsonObject): String {
        val id = (sentence["id"] as? JsonPrimitive)?.contentOrNull
        val res = id?.let(SENTENCE_IDS::get) ?: return context.getString(R.string.error_bridge_answer)
        val args = (sentence["args"] as? JsonArray).orEmpty().map(::argument)
        return context.getString(res, *args.toTypedArray())
    }

    private fun argument(arg: JsonElement): Any = when (arg) {
        is JsonObject -> resolve(arg)
        is JsonPrimitive -> if (arg.isString) arg.content else arg.longOrNull ?: arg.content
        else -> ""
    }

    private companion object {
        val SAID = setOf("error", "check_error", "sentence", "note")
        val LISTS = setOf("images")
    }
}
