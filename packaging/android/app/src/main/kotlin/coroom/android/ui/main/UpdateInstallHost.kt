package coroom.android.ui.main

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import coroom.android.R
import coroom.android.platform.UpdateInstaller
import coroom.android.ui.components.CoroomIcon
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
fun UpdateInstallHost(pendingInstall: String?, onHandled: () -> Unit, onFailed: (String?) -> Unit) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(UpdateInstaller.canInstall(context)) }
    var sentToSettings by rememberSaveable { mutableStateOf(false) }
    val pending by rememberUpdatedState(pendingInstall)
    LifecycleResumeEffect(Unit) {
        allowed = UpdateInstaller.canInstall(context)
        if (!allowed && sentToSettings && pending != null) {
            sentToSettings = false
            onHandled()
        }
        onPauseOrDispose { }
    }
    LaunchedEffect(pendingInstall, allowed) {
        val path = pendingInstall ?: return@LaunchedEffect
        if (!allowed) return@LaunchedEffect
        sentToSettings = false
        val result = withContext(Dispatchers.IO) { runCatching { UpdateInstaller.install(context, path) } }
        onHandled()
        result.exceptionOrNull()?.let { onFailed(it.message) }
    }
    if (pendingInstall != null && !allowed && !sentToSettings) {
        AlertDialog(
            onDismissRequest = onHandled,
            icon = { CoroomIcon(R.drawable.ic_shield_check, contentDescription = null, tint = MaterialTheme.colorScheme.primary) },
            title = { Text(stringResource(R.string.update_unknown_sources_title)) },
            text = { Text(stringResource(R.string.update_unknown_sources_body)) },
            confirmButton = {
                TextButton(onClick = {
                    sentToSettings = true
                    if (runCatching { context.startActivity(UpdateInstaller.unknownSourcesIntent(context)) }.isFailure) {
                        sentToSettings = false
                        onHandled()
                    }
                }) { Text(stringResource(R.string.update_unknown_sources_open)) }
            },
            dismissButton = {
                TextButton(onClick = onHandled) { Text(stringResource(R.string.update_unknown_sources_later)) }
            },
        )
    }
}
