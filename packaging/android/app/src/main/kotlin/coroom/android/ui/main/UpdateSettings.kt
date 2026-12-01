package coroom.android.ui.main

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.UpdateState
import coroom.android.settings.UPDATE_INTERVALS
import coroom.android.ui.components.RowDivider
import coroom.android.ui.components.SecondaryButton
import coroom.android.ui.theme.CoroomText
import kotlin.math.roundToLong

@Composable
private fun ago(lastCheckSeconds: Long): String {
    val seconds = (System.currentTimeMillis() / 1000 - lastCheckSeconds).coerceAtLeast(0)
    return when {
        seconds < 60 -> stringResource(R.string.time_now)
        seconds < 3_600 -> stringResource(R.string.time_minutes_ago, (seconds / 60).toInt())
        seconds < 86_400 -> stringResource(R.string.time_hours_ago, (seconds / 3_600).toInt())
        else -> stringResource(R.string.time_days_ago, (seconds / 86_400).toInt())
    }
}

@Composable
fun UpdateSettings(update: UpdateState?, intervalHours: Int, actions: UpdateActions) {
    val colors = MaterialTheme.colorScheme
    val state = update ?: UpdateState()
    val version = state.version.orEmpty()
    Column(
        modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 12.dp, top = 12.dp, bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(stringResource(R.string.update_status_title), style = CoroomText.itemBody, color = colors.onSurface)
        val text = when {
            state.checking -> stringResource(R.string.update_checking)
            state.stage == "downloading" -> state.totalBytes?.let {
                stringResource(R.string.update_downloading, version, state.percent, (it / 1e6).roundToLong().toInt())
            } ?: stringResource(R.string.update_downloading_no_size, version, state.percent)
            state.stage == "paused" -> stringResource(
                if (state.waiting == "metered") R.string.update_paused_metered else R.string.update_paused,
                version,
                state.percent,
            )
            state.stage == "ready" -> stringResource(R.string.update_ready_about, version)
            state.stage == "failed" -> stringResource(R.string.update_failed_about, version, state.error.orEmpty().trimEnd('.'))
            state.stage == "notice" && state.version != null ->
                stringResource(R.string.update_notice_about, version, state.current)
            state.checkError != null -> stringResource(R.string.update_check_failed, state.checkError.trimEnd('.'))
            state.lastCheck != null -> stringResource(R.string.update_up_to_date, ago(state.lastCheck))
            else -> stringResource(R.string.update_never_checked)
        }
        Text(text, style = CoroomText.supporting, color = colors.onSurfaceVariant)
        Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
            when {
                state.checking -> SecondaryButton(
                    text = stringResource(R.string.update_checking_button),
                    onClick = {},
                    enabled = false,
                )
                state.stage == "downloading" || state.stage == "paused" -> LinearProgressIndicator(
                    progress = { state.percent / 100f },
                    modifier = Modifier.padding(vertical = 18.dp).width(160.dp),
                    color = if (state.stage == "paused") colors.outline else colors.primary,
                )
                state.stage == "ready" -> Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    NewsButton(state, contentColor = colors.primary)
                    RestartButton(stringResource(R.string.update_restart), state, actions.install)
                }
                state.stage == "failed" -> SecondaryButton(
                    text = stringResource(R.string.action_retry),
                    onClick = actions.retry,
                )
                state.stage == "notice" && state.version != null -> SeeButton(state)
                else -> SecondaryButton(
                    text = stringResource(R.string.update_check_now),
                    onClick = actions.checkNow,
                    enabled = state.enabled,
                )
            }
        }
    }
    RowDivider()
    ToggleRow(
        title = stringResource(R.string.update_auto),
        body = stringResource(R.string.update_auto_body),
        checked = state.auto && state.enabled,
        enabled = state.enabled,
        onChange = actions.setAuto,
    )
    RowDivider()
    ToggleRow(
        title = stringResource(R.string.update_check),
        body = stringResource(R.string.update_check_body),
        checked = state.enabled,
        enabled = true,
        onChange = actions.setCheck,
    ) {
        if (state.enabled) IntervalChoice(intervalHours, actions.setInterval)
    }
}

@Composable
private fun ToggleRow(
    title: String,
    body: String,
    checked: Boolean,
    enabled: Boolean,
    onChange: (Boolean) -> Unit,
    below: @Composable () -> Unit = {},
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .toggleable(value = checked, enabled = enabled, onValueChange = onChange, role = Role.Switch)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Column(modifier = Modifier.weight(1f)) {
                Text(title, style = CoroomText.itemBody, color = MaterialTheme.colorScheme.onSurface)
                Text(body, style = CoroomText.supporting, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Switch(checked = checked, onCheckedChange = null, enabled = enabled)
        }
        below()
    }
}

@Composable
private fun IntervalChoice(hours: Int, onChoose: (Int) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val label = @Composable { value: Int ->
        stringResource(if (value == 24) R.string.update_daily else R.string.update_weekly)
    }
    Box {
        SecondaryButton(text = label(hours), onClick = { open = true }, trailingIcon = R.drawable.ic_chevron_down)
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            UPDATE_INTERVALS.forEach { value ->
                DropdownMenuItem(
                    text = { Text(label(value)) },
                    onClick = {
                        open = false
                        onChoose(value)
                    },
                )
            }
        }
    }
}
