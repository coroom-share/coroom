package coroom.android.ui.room

import android.app.Activity
import android.content.Intent

private const val EXTRA_FAILED_CODE = "coroom.android.extra.FAILED_CODE"
private const val EXTRA_FAILED_ERROR = "coroom.android.extra.FAILED_ERROR"
private const val RESULT_JOIN_FAILED = Activity.RESULT_FIRST_USER

internal fun Activity.finishWithJoinFailure(code: String, error: String) {
    setResult(RESULT_JOIN_FAILED, Intent().putExtra(EXTRA_FAILED_CODE, code).putExtra(EXTRA_FAILED_ERROR, error))
    finish()
}

fun joinFailure(resultCode: Int, data: Intent?): Pair<String, String>? {
    if (resultCode != RESULT_JOIN_FAILED || data == null) return null
    val code = data.getStringExtra(EXTRA_FAILED_CODE) ?: return null
    return code to data.getStringExtra(EXTRA_FAILED_ERROR).orEmpty()
}
