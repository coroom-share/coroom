package coroom.android.ui.main

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.ServerProbe
import coroom.android.bridge.formatFingerprint
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.LabeledField
import coroom.android.ui.components.PrimaryButton
import coroom.android.ui.components.TonalCard
import coroom.android.ui.text
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun LabeledFieldServer(state: LoginUiState, onUrl: (String) -> Unit, onProbeNow: () -> Unit) {
    val probe = state.probe
    val supporting = when {
        state.probing -> stringResource(R.string.login_probing)
        probe != null && probe.udpReachable == false -> stringResource(R.string.login_probe_no_udp_server)
        probe != null && !probe.http3 -> stringResource(R.string.login_probe_tcp_only)
        probe != null -> stringResource(R.string.login_probe_ok, probe.name, probe.version)
        else -> stringResource(R.string.login_server_hint)
    }
    LabeledField(
        label = stringResource(R.string.login_server),
        value = state.url,
        onValueChange = onUrl,
        placeholder = stringResource(R.string.login_server_placeholder),
        supporting = supporting,
        error = state.probeError?.let { stringResource(R.string.login_probe_failed, it) },
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
        onImeAction = onProbeNow,
        trailing = when {
            state.probing -> {
                { CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp) }
            }
            probe != null && state.trust != TrustState.Rejected -> {
                {
                    CoroomIcon(
                        R.drawable.ic_shield_check,
                        contentDescription = stringResource(R.string.login_server_ok),
                        tint = CoroomTheme.colors.success,
                    )
                }
            }
            else -> null
        },
    )
}

@Composable
internal fun TrustCard(probe: ServerProbe, trust: TrustState, onTrust: (Boolean) -> Unit) {
    val extra = CoroomTheme.colors
    TonalCard(
        containerColor = extra.warningContainer,
        contentColor = extra.onWarningContainer,
        outlined = false,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                CoroomIcon(R.drawable.ic_shield_alert, contentDescription = null, tint = extra.warningAccent)
                Text(
                    text = stringResource(
                        when (trust) {
                            TrustState.Trusted -> R.string.trust_title_trusted
                            TrustState.Rejected -> R.string.trust_title_rejected
                            else -> R.string.trust_title
                        },
                    ),
                    style = CoroomText.itemTitle,
                )
            }
            Text(
                text = stringResource(
                    when (trust) {
                        TrustState.Trusted -> R.string.trust_body_trusted
                        TrustState.Rejected -> R.string.trust_body_rejected
                        else -> R.string.trust_body
                    },
                ),
                style = CoroomText.supporting,
            )
            probe.untrusted?.takeIf { it.isNotBlank() && trust == TrustState.Ask }?.let { reason ->
                Text(text = stringResource(R.string.trust_reason, reason), style = CoroomText.supporting)
            }
            Text(
                text = formatFingerprint(probe.fingerprint),
                style = CoroomText.mono,
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(MaterialTheme.shapes.small)
                    .background(extra.warningCode)
                    .padding(horizontal = 12.dp, vertical = 10.dp),
            )
            if (trust == TrustState.Ask) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(
                        onClick = { onTrust(false) },
                        colors = ButtonDefaults.textButtonColors(contentColor = extra.warningAccent),
                    ) { Text(stringResource(R.string.trust_reject)) }
                    PrimaryButton(
                        text = stringResource(R.string.trust_accept),
                        onClick = { onTrust(true) },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = extra.warningAccent,
                            contentColor = extra.onWarningAccent,
                        ),
                    )
                }
            } else if (trust == TrustState.Rejected) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    TextButton(
                        onClick = { onTrust(true) },
                        colors = ButtonDefaults.textButtonColors(contentColor = extra.warningAccent),
                    ) { Text(stringResource(R.string.trust_accept_anyway)) }
                }
            }
        }
    }
}

@Preview(name = "Server", widthDp = 390, heightDp = 844)
@Composable
private fun ServerScreenPreview() {
    CoroomTheme(dynamicColor = false) {
        ServerScreen(
            state = LoginUiState(
                url = "https://coroom.example.com",
                probe = ServerProbe(
                    name = "coroom-server",
                    version = "1.0.0",
                    http3 = true,
                    udpReachable = true,
                    fingerprint = "3FA10C77B29D41E8056CD32A9F107BC4",
                    untrusted = "self-signed",
                ),
                trust = TrustState.Ask,
                username = "ana",
                password = "change-me",
            ),
            sessionLost = false,
            onUrl = {}, onProbeNow = {}, onTrust = {}, onUsername = {}, onPassword = {},
            onPasswordRepeat = {}, onInvitation = {}, onDisplayName = {}, onToggleInvitation = {}, onSubmit = {},
        )
    }
}
