package coroom.android.ui.main

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.animation.Crossfade
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coroom.android.R
import coroom.android.ui.components.Notice
import coroom.android.ui.components.PrimaryButton
import coroom.android.ui.components.SecondaryButton
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.Tone
import kotlinx.serialization.Serializable

@Serializable
data object HomeRoute

@Serializable
data object FriendsRoute

@Serializable
data object SettingsRoute

internal data class Tab(val route: Any, @StringRes val label: Int, @DrawableRes val icon: Int)

internal val Tabs = listOf(
    Tab(HomeRoute, R.string.tab_home, R.drawable.ic_house),
    Tab(FriendsRoute, R.string.tab_friends, R.drawable.ic_users),
    Tab(SettingsRoute, R.string.tab_settings, R.drawable.ic_settings),
)

@Composable
fun MainApp(
    main: MainViewModel,
    login: LoginViewModel,
    onEnableNotifications: () -> Unit,
) {
    val state by main.state.collectAsStateWithLifecycle()
    Crossfade(targetState = state.phase::class, label = "phase") { phaseClass ->
        when (phaseClass) {
            MainPhase.SignedIn::class -> SignedInApp(main, state, onEnableNotifications)
            MainPhase.SignedOut::class -> {
                val form by login.state.collectAsStateWithLifecycle()
                ServerScreen(
                    state = form,
                    sessionLost = (state.phase as? MainPhase.SignedOut)?.sessionLost == true,
                    onUrl = login::setUrl,
                    onProbeNow = login::probeNow,
                    onTrust = login::trust,
                    onUsername = login::setUsername,
                    onPassword = login::setPassword,
                    onPasswordRepeat = login::setPasswordRepeat,
                    onInvitation = login::setInvitation,
                    onDisplayName = login::setDisplayName,
                    onToggleInvitation = login::toggleInvitationMode,
                    onSubmit = login::submit,
                    update = state.update,
                    updates = main.updateActions,
                )
            }
            else -> StartupScreen(state.phase, onRetry = main::retryResume, onSignInAgain = main::signInAgain)
        }
    }
    UpdateInstallHost(state.pendingInstall, onHandled = main::installHandled, onFailed = main::installFailed)
}

@Composable
private fun StartupScreen(phase: MainPhase, onRetry: () -> Unit, onSignInAgain: () -> Unit) {
    Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) {
        Box(modifier = Modifier.fillMaxSize().safeDrawingPadding().padding(24.dp), contentAlignment = Alignment.Center) {
            when (phase) {
                is MainPhase.Failed -> Notice(
                    title = stringResource(R.string.startup_failed_title),
                    body = phase.message,
                    icon = R.drawable.ic_triangle_alert,
                    tone = Tone.Error,
                    modifier = Modifier.widthIn(max = 480.dp),
                )
                is MainPhase.ResumeFailed -> Notice(
                    title = stringResource(R.string.resume_failed_title),
                    body = stringResource(R.string.resume_failed_body, phase.message),
                    icon = R.drawable.ic_wifi_off,
                    modifier = Modifier.widthIn(max = 480.dp),
                    actions = {
                        SecondaryButton(stringResource(R.string.resume_other_account), onSignInAgain)
                        PrimaryButton(stringResource(R.string.action_retry), onRetry, icon = R.drawable.ic_refresh_cw)
                    },
                )
                else -> Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    CircularProgressIndicator()
                    Text(
                        text = stringResource(if (phase == MainPhase.Resuming) R.string.startup_resuming else R.string.startup_starting),
                        style = CoroomText.body,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}
