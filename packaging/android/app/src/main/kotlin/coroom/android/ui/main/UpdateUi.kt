package coroom.android.ui.main

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.ProtocolGap
import coroom.android.bridge.UpdateState
import coroom.android.ui.components.Notice
import coroom.android.ui.components.PrimaryButton
import coroom.android.ui.components.SecondaryButton
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme
import coroom.android.ui.theme.Tone

data class UpdateActions(
    val checkNow: () -> Unit = {},
    val retry: () -> Unit = {},
    val updateNow: () -> Unit = {},
    val install: () -> Unit = {},
    val setCheck: (Boolean) -> Unit = {},
    val setAuto: (Boolean) -> Unit = {},
    val setInterval: (Int) -> Unit = {},
) {
    companion object {
        val None = UpdateActions()
    }
}

private fun sentence(error: String?): String =
    error.orEmpty().trim().trimEnd('.').replaceFirstChar { it.uppercaseChar() }

@Composable
internal fun RestartButton(
    text: String,
    update: UpdateState,
    onInstall: () -> Unit,
    colors: ButtonColors = ButtonDefaults.buttonColors(),
) {
    val reason = stringResource(R.string.update_close_room)
    PrimaryButton(
        text = text,
        onClick = onInstall,
        enabled = update.canInstall,
        icon = R.drawable.ic_rotate_ccw,
        colors = colors,
        modifier = if (update.canInstall) Modifier else Modifier.semantics { stateDescription = reason },
    )
}

@Composable
internal fun NewsButton(update: UpdateState, contentColor: Color) {
    val uri = LocalUriHandler.current
    SecondaryButton(
        text = stringResource(R.string.update_news),
        onClick = { runCatching { uri.openUri(update.url) } },
        contentColor = contentColor,
    )
}

@Composable
internal fun SeeButton(update: UpdateState, colors: ButtonColors = ButtonDefaults.buttonColors()) {
    val uri = LocalUriHandler.current
    PrimaryButton(
        text = stringResource(R.string.update_see),
        onClick = { runCatching { uri.openUri(update.url) } },
        icon = R.drawable.ic_external_link,
        colors = colors,
    )
}

@Composable
fun UpdateBanner(update: UpdateState?, actions: UpdateActions) {
    if (update == null || !update.enabled) return
    val version = update.version ?: return
    val colors = MaterialTheme.colorScheme
    when (update.stage) {
        "ready" -> Notice(
            icon = R.drawable.ic_download,
            title = stringResource(R.string.update_ready_title, version),
            body = if (update.roomOpen) {
                stringResource(R.string.update_ready_room)
            } else {
                stringResource(R.string.update_ready_body, update.current)
            },
            tone = Tone.Info,
            actions = {
                NewsButton(update, contentColor = colors.onPrimaryContainer)
                RestartButton(stringResource(R.string.update_restart), update, actions.install)
            },
        )
        "failed" -> Notice(
            icon = R.drawable.ic_circle_alert,
            title = stringResource(R.string.update_failed_title, version),
            body = stringResource(R.string.update_failed_body, sentence(update.error)),
            tone = Tone.Error,
            actions = {
                SecondaryButton(
                    text = stringResource(R.string.action_retry),
                    onClick = actions.retry,
                    contentColor = colors.onErrorContainer,
                )
            },
        )
        "notice" -> Notice(
            icon = R.drawable.ic_info,
            title = stringResource(R.string.update_available, version, update.current),
            body = "",
            tone = Tone.Info,
            actions = { SeeButton(update) },
        )
        else -> Unit
    }
}

@Composable
fun ProtocolBanner(host: String, gap: ProtocolGap, update: UpdateState?, actions: UpdateActions) {
    if (!gap.clientOlder) {
        Notice(
            icon = R.drawable.ic_server,
            title = stringResource(R.string.protocol_server_older_title),
            body = stringResource(R.string.protocol_server_older_body, host, gap.server, gap.client),
            tone = Tone.Error,
        )
        return
    }
    val known = update?.takeIf { it.version != null }
    Notice(
        icon = R.drawable.ic_triangle_alert,
        title = stringResource(R.string.protocol_client_older_title),
        body = stringResource(R.string.protocol_client_older_body, host, gap.server, gap.client),
        tone = Tone.Warning,
        actions = known?.let { { ProtocolUpdateAction(it, actions) } },
    )
}

@Composable
private fun ProtocolUpdateAction(known: UpdateState, actions: UpdateActions) {
    val colors = MaterialTheme.colorScheme
    val extra = CoroomTheme.colors
    val warningButton = ButtonDefaults.buttonColors(
        containerColor = extra.warningAccent,
        contentColor = extra.onWarningAccent,
    )
    when {
        !known.auto -> SeeButton(known, colors = warningButton)
        known.stage == "ready" -> RestartButton(
            stringResource(R.string.protocol_update_restart),
            known,
            actions.install,
            colors = warningButton,
        )
        known.stage == "downloading" || known.stage == "paused" -> Row(
            modifier = Modifier.heightIn(min = 40.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            LinearProgressIndicator(
                progress = { known.percent / 100f },
                modifier = Modifier.width(140.dp),
                color = if (known.stage == "paused") colors.outline else extra.warningAccent,
            )
            Text(
                stringResource(R.string.protocol_percent, known.percent),
                style = CoroomText.figure,
                color = extra.onWarningContainer,
            )
        }
        else -> PrimaryButton(
            text = stringResource(R.string.protocol_download_update),
            onClick = actions.updateNow,
            enabled = !known.roomOpen,
            icon = R.drawable.ic_download,
            colors = warningButton,
        )
    }
}
