package coroom.android.ui.main

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.TouchMode
import coroom.android.ui.components.ListCard
import coroom.android.ui.components.RowDivider
import coroom.android.ui.theme.CoroomText

@Composable
fun SettingsScreen(
    state: MainUiState,
    contentPadding: PaddingValues,
    onTouchMode: (TouchMode) -> Unit,
    onGameVolume: (Int) -> Unit,
    onJoinMuted: (Boolean) -> Unit,
    onNotify: (Boolean) -> Unit,
    onEnableNotifications: () -> Unit,
    onLogout: () -> Unit,
    onShareLog: () -> Unit,
    updates: UpdateActions = UpdateActions.None,
    checks: ChecksActions = ChecksActions(),
) {
    val colors = MaterialTheme.colorScheme
    val settings = state.settings
    var confirmLogout by rememberSaveable { mutableStateOf(false) }
    var showLicenses by rememberSaveable { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(contentPadding),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(
            modifier = Modifier
                .widthIn(max = CONTENT_MAX_WIDTH)
                .fillMaxWidth()
                .padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = stringResource(R.string.settings_title),
                style = CoroomText.screenTitle,
                color = colors.onSurface,
                modifier = Modifier.padding(horizontal = 4.dp).semantics { heading() },
            )
            JoinChecksSection(state.readiness, state.focusDiagnostics, checks.onFocused, checks.onCheckAgain)

            TouchSection(settings.touchMode, onTouchMode)

            PadsSection(state)

            SettingsHeader(stringResource(R.string.settings_video_audio))
            ListCard {
                SettingsRow(
                    title = stringResource(R.string.settings_quality),
                    body = stringResource(R.string.settings_quality_auto),
                )
                RowDivider()
                VolumeRow(settings.gameVolume, onGameVolume)
                RowDivider()
                SwitchRow(
                    title = stringResource(R.string.settings_join_muted),
                    body = null,
                    checked = settings.joinMuted,
                    onChange = onJoinMuted,
                )
            }

            SettingsHeader(stringResource(R.string.settings_notices))
            ListCard {
                SwitchRow(
                    title = stringResource(R.string.settings_notify),
                    body = stringResource(R.string.settings_notify_body),
                    checked = settings.notifyInvitations,
                    onChange = { on -> if (on) onEnableNotifications() else onNotify(false) },
                )
            }

            AccountSection(state, onLogout = { confirmLogout = true })

            SettingsHeader(stringResource(R.string.update_section))
            ListCard {
                UpdateSettings(state.update, settings.updatesIntervalHours, updates)
            }

            HelpSection(onShareLog, onLicenses = { showLicenses = true })
        }
    }

    if (confirmLogout) {
        AlertDialog(
            onDismissRequest = { confirmLogout = false },
            title = { Text(stringResource(R.string.logout_title)) },
            text = { Text(stringResource(R.string.logout_body)) },
            confirmButton = {
                TextButton(onClick = {
                    confirmLogout = false
                    onLogout()
                }) { Text(stringResource(R.string.settings_logout), color = colors.error) }
            },
            dismissButton = { TextButton(onClick = { confirmLogout = false }) { Text(stringResource(R.string.action_cancel)) } },
        )
    }
    if (showLicenses) LicensesDialog(onDismiss = { showLicenses = false })
}

@Composable
private fun TouchSection(touchMode: TouchMode, onTouchMode: (TouchMode) -> Unit) {
    SettingsHeader(stringResource(R.string.settings_touch))
    ListCard(modifier = Modifier.selectableGroup()) {
        TouchOption(
            title = stringResource(R.string.touch_trackpad),
            body = stringResource(R.string.touch_trackpad_body),
            selected = touchMode == TouchMode.Trackpad,
            onSelect = { onTouchMode(TouchMode.Trackpad) },
        )
        RowDivider()
        TouchOption(
            title = stringResource(R.string.touch_direct),
            body = stringResource(R.string.touch_direct_body),
            selected = touchMode == TouchMode.Direct,
            onSelect = { onTouchMode(TouchMode.Direct) },
        )
    }
}

@Composable
private fun PadsSection(state: MainUiState) {
    SettingsHeader(stringResource(R.string.settings_pads))
    ListCard {
        val names = state.bridgePads?.map { it.deviceId to it.name } ?: state.pads.map { it.deviceId to it.name }
        if (names.isEmpty()) {
            SettingsRow(
                title = stringResource(R.string.pads_empty_title),
                body = stringResource(R.string.pads_empty_body),
                icon = R.drawable.ic_gamepad_2,
            )
        }
        names.forEachIndexed { index, (deviceId, name) ->
            if (index > 0) RowDivider()
            val vibrates = state.pads.firstOrNull { it.deviceId == deviceId }?.canVibrate ?: true
            SettingsRow(
                title = name.ifBlank { stringResource(R.string.pads_unnamed) },
                body = stringResource(if (vibrates) R.string.pads_as_xbox else R.string.pads_as_xbox_no_rumble),
                icon = R.drawable.ic_gamepad_2,
            )
        }
    }
}
