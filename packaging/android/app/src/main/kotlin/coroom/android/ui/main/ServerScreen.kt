package coroom.android.ui.main

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.UpdateState
import coroom.android.bridge.displayHost
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.LabeledField
import coroom.android.ui.components.Notice
import coroom.android.ui.components.PrimaryButton
import coroom.android.ui.text
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.Tone

@Composable
fun ServerScreen(
    state: LoginUiState,
    sessionLost: Boolean,
    onUrl: (String) -> Unit,
    onProbeNow: () -> Unit,
    onTrust: (Boolean) -> Unit,
    onUsername: (String) -> Unit,
    onPassword: (String) -> Unit,
    onPasswordRepeat: (String) -> Unit,
    onInvitation: (String) -> Unit,
    onDisplayName: (String) -> Unit,
    onToggleInvitation: () -> Unit,
    onSubmit: () -> Unit,
    update: UpdateState? = null,
    updates: UpdateActions = UpdateActions.None,
) {
    val colors = MaterialTheme.colorScheme
    Surface(color = colors.background, modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .safeDrawingPadding()
                .verticalScroll(rememberScrollState()),
            contentAlignment = Alignment.TopCenter,
        ) {
            Column(
                modifier = Modifier
                    .widthIn(max = 560.dp)
                    .fillMaxWidth()
                    .padding(start = 20.dp, end = 20.dp, top = 40.dp, bottom = 24.dp)
                    .animateContentSize(),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Column(
                    modifier = Modifier.padding(bottom = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    CoroomIcon(R.drawable.ic_radio, contentDescription = null, tint = colors.primary, size = 40.dp)
                    Text(stringResource(R.string.login_title), style = CoroomText.greeting, color = colors.onSurface)
                    Text(stringResource(R.string.login_intro), style = CoroomText.body, color = colors.onSurfaceVariant)
                }

                if (sessionLost) {
                    Notice(
                        title = stringResource(R.string.login_session_lost_title),
                        body = stringResource(R.string.login_session_lost_body),
                        icon = R.drawable.ic_shield_alert,
                    )
                }

                LabeledFieldServer(state, onUrl, onProbeNow)

                state.probe?.protocolGap?.let { ProtocolBanner(displayHost(state.url), it, update, updates) }

                AnimatedVisibility(
                    visible = state.probe != null && state.trust != TrustState.NotNeeded,
                    enter = fadeIn() + expandVertically(),
                    exit = fadeOut() + shrinkVertically(),
                ) {
                    state.probe?.let { TrustCard(it, state.trust, onTrust) }
                }

                LabeledField(
                    label = stringResource(R.string.login_username),
                    value = state.username,
                    onValueChange = onUsername,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii, imeAction = ImeAction.Next),
                )
                LabeledField(
                    label = stringResource(if (state.invitationMode) R.string.login_password_new else R.string.login_password),
                    value = state.password,
                    onValueChange = onPassword,
                    supporting = if (state.invitationMode) stringResource(R.string.login_password_hint) else null,
                    secret = true,
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Password,
                        imeAction = if (state.invitationMode) ImeAction.Next else ImeAction.Done,
                    ),
                    onImeAction = if (state.invitationMode) null else onSubmit,
                )
                AnimatedVisibility(visible = state.invitationMode) {
                    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        LabeledField(
                            label = stringResource(R.string.login_password_repeat),
                            value = state.passwordRepeat,
                            onValueChange = onPasswordRepeat,
                            secret = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Next),
                        )
                        LabeledField(
                            label = stringResource(R.string.login_invitation),
                            value = state.invitation,
                            onValueChange = onInvitation,
                            supporting = stringResource(R.string.login_invitation_hint),
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii, imeAction = ImeAction.Next),
                        )
                        LabeledField(
                            label = stringResource(R.string.login_display_name),
                            value = state.displayName,
                            onValueChange = onDisplayName,
                            supporting = stringResource(R.string.login_display_name_hint),
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                            onImeAction = onSubmit,
                        )
                    }
                }

                state.error?.let { error ->
                    Notice(
                        title = stringResource(R.string.login_error_title),
                        body = error.text(),
                        icon = R.drawable.ic_triangle_alert,
                        tone = Tone.Error,
                        modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                    )
                }

                Column(modifier = Modifier.padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    PrimaryButton(
                        text = stringResource(
                            when {
                                state.busy && state.invitationMode -> R.string.login_creating
                                state.busy -> R.string.login_signing_in
                                state.invitationMode -> R.string.login_create_account
                                else -> R.string.login_sign_in
                            },
                        ),
                        onClick = onSubmit,
                        enabled = state.canSubmit,
                        modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp),
                    )
                    TextButton(
                        onClick = onToggleInvitation,
                        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                    ) {
                        Text(
                            stringResource(if (state.invitationMode) R.string.login_have_account else R.string.login_have_invitation),
                        )
                    }
                }
            }
        }
    }
}
