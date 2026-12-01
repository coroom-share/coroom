package coroom.android.ui.main

import android.content.Intent
import android.provider.Settings as AndroidSettings
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import coroom.android.BuildConfig
import coroom.android.R
import coroom.android.ui.components.Avatar
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.ListCard
import coroom.android.ui.components.SecondaryButton
import coroom.android.ui.components.SectionHeader
import coroom.android.ui.components.serverDotColor
import coroom.android.ui.theme.CoroomText

@Composable
internal fun AccountSection(state: MainUiState, onLogout: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    SettingsHeader(stringResource(R.string.settings_account))
    state.account?.let { account ->
        ListCard {
            Row(
                modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 12.dp, top = 12.dp, bottom = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Avatar(
                    name = account.shownName,
                    seed = account.userId,
                    size = 48.dp,
                    user = account.userId,
                    avatar = account.avatar,
                    lamp = serverDotColor(state.serverOnline),
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(account.shownName, style = CoroomText.itemTitle, color = colors.onSurface)
                    Text(
                        stringResource(R.string.settings_account_detail, account.username, account.serverHost),
                        style = CoroomText.supporting,
                        color = colors.onSurfaceVariant,
                    )
                    Text(
                        stringResource(
                            when (state.serverOnline) {
                                true -> R.string.settings_server_online
                                false -> R.string.settings_server_offline
                                null -> R.string.settings_server_connecting
                            },
                        ),
                        style = CoroomText.supporting,
                        color = colors.onSurfaceVariant,
                    )
                }
                SecondaryButton(
                    text = stringResource(R.string.settings_logout),
                    onClick = onLogout,
                    contentColor = colors.error,
                )
            }
        }
    }
}

@Composable
internal fun HelpSection(onShareLog: () -> Unit, onLicenses: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val context = LocalContext.current
    SettingsHeader(stringResource(R.string.settings_help))
    ListCard {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(role = Role.Button, onClick = onShareLog)
                .heightIn(min = 56.dp)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            CoroomIcon(R.drawable.ic_file_text, contentDescription = null)
            Column(modifier = Modifier.weight(1f)) {
                Text(stringResource(R.string.settings_log), style = CoroomText.itemBody, color = colors.onSurface)
                Text(
                    stringResource(R.string.settings_log_body),
                    style = CoroomText.supporting,
                    color = colors.onSurfaceVariant,
                )
            }
        }
    }

    Row(
        modifier = Modifier.fillMaxWidth().padding(start = 4.dp, top = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = stringResource(R.string.settings_version, BuildConfig.VERSION_NAME),
            style = CoroomText.supporting,
            color = colors.onSurfaceVariant,
            modifier = Modifier.weight(1f),
        )
        TextButton(onClick = onLicenses) { Text(stringResource(R.string.settings_licenses)) }
        TextButton(onClick = {
            context.startActivity(
                Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, "package:${context.packageName}".toUri()),
            )
        }) { Text(stringResource(R.string.settings_system)) }
    }
}

internal val CONTENT_MAX_WIDTH = 720.dp

@Composable
internal fun SettingsHeader(text: String) {
    SectionHeader(
        text = text,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(top = 16.dp),
    )
}

@Composable
internal fun SettingsRow(title: String, body: String?, icon: Int? = null) {
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        if (icon != null) CoroomIcon(icon, contentDescription = null)
        Column(modifier = Modifier.weight(1f)) {
            Text(title, style = CoroomText.itemBody, color = MaterialTheme.colorScheme.onSurface)
            if (body != null) Text(body, style = CoroomText.supporting, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
internal fun TouchOption(title: String, body: String, selected: Boolean, onSelect: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .selectable(selected = selected, onClick = onSelect, role = Role.RadioButton)
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        RadioButton(selected = selected, onClick = null)
        Column(modifier = Modifier.weight(1f)) {
            Text(title, style = CoroomText.itemBody, color = MaterialTheme.colorScheme.onSurface)
            Text(body, style = CoroomText.supporting, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
internal fun SwitchRow(title: String, body: String?, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .toggleable(value = checked, onValueChange = onChange, role = Role.Switch)
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(title, style = CoroomText.itemBody, color = MaterialTheme.colorScheme.onSurface)
            if (body != null) Text(body, style = CoroomText.supporting, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Switch(checked = checked, onCheckedChange = null)
    }
}
