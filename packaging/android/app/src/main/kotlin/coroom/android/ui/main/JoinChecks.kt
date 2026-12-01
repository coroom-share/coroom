package coroom.android.ui.main

import androidx.annotation.StringRes
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.ReadinessRow
import coroom.android.ui.components.Lamp
import coroom.android.ui.components.ListCard
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme

private val GUEST_CHECKS = listOf(
    "video_decoder" to R.string.readiness_video_decoder,
    "controllers_readable" to R.string.readiness_controllers_readable,
)

data class ChecksActions(val onCheckAgain: () -> Unit = {}, val onFocused: () -> Unit = {})

internal val List<ReadinessRow>?.pending: Boolean get() = this?.any { it.failure != null } == true

@Composable
internal fun JoinChecksSection(rows: List<ReadinessRow>?, focus: Boolean, onFocused: () -> Unit, onCheckAgain: () -> Unit) {
    val firstFailed = rows?.firstOrNull { it.failure != null }?.check
    val requester = remember { FocusRequester() }
    LaunchedEffect(focus, rows) {
        if (!focus || rows == null) return@LaunchedEffect
        if (firstFailed != null) runCatching { requester.requestFocus() }
        onFocused()
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(modifier = Modifier.weight(1f)) { SettingsHeader(stringResource(R.string.readiness_join)) }
        TextButton(onClick = onCheckAgain, modifier = Modifier.padding(top = 16.dp)) {
            Text(stringResource(R.string.readiness_check_again))
        }
    }
    ListCard {
        GUEST_CHECKS.forEach { (check, label) ->
            val row = rows?.firstOrNull { it.check == check }
            val modifier = if (check == firstFailed) Modifier.focusRequester(requester) else Modifier
            CheckRow(label, checking = rows == null, failure = row?.failure, modifier = modifier)
        }
    }
}

@Composable
private fun CheckRow(@StringRes label: Int, checking: Boolean, failure: String?, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .semantics(mergeDescendants = true) {}
            .focusable()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        if (checking) {
            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
        } else {
            Lamp(if (failure == null) CoroomTheme.colors.successDot else colors.error)
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(stringResource(label), style = CoroomText.itemBody, color = colors.onSurface)
            if (!checking) {
                Text(
                    failure ?: stringResource(R.string.readiness_ready),
                    style = CoroomText.supporting,
                    color = if (failure == null) colors.onSurfaceVariant else colors.error,
                )
            }
        }
    }
}

@Composable
internal fun PendingLine(onOpen: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Lamp(CoroomTheme.colors.cautionDot)
        Text(
            stringResource(R.string.readiness_pending),
            style = CoroomText.supporting,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.weight(1f),
        )
        TextButton(onClick = onOpen) { Text(stringResource(R.string.readiness_open)) }
    }
}
