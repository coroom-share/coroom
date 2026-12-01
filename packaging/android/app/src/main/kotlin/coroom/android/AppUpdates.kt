package coroom.android

import coroom.android.bridge.updateCheck
import coroom.android.bridge.updateConfigure
import coroom.android.bridge.updateSetMetered
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

internal fun AppContainer.manageUpdates() {
    val dir = java.io.File(app.cacheDir, "updates").absolutePath
    val noticeOnly = BuildConfig.DEBUG
    scope.launch {
        settings.settings
            .map { Triple(it.updatesCheck, it.updatesAuto, it.updatesIntervalHours) }
            .distinctUntilChanged()
            .collect { (check, auto, interval) ->
                val lastCheck = settings.settings.first().updatesLastCheck
                runCatching {
                    repository.updateConfigure(dir, check, auto, interval, lastCheck, noticeOnly)
                }
                runCatching { repository.updateSetMetered(network.metered.value) }
                runCatching { repository.updateCheck(manual = false) }
            }
    }
    scope.launch {
        network.metered.collect { metered -> runCatching { repository.updateSetMetered(metered) } }
    }
    scope.launch {
        repository.update.map { it?.lastCheck }.distinctUntilChanged().collect { at ->
            if (at != null) settings.setUpdatesLastCheck(at)
        }
    }
    scope.launch {
        _foreground.collectLatest { foreground ->
            while (foreground) {
                runCatching { repository.updateCheck(manual = false) }
                delay(UPDATE_POLL_MS)
            }
        }
    }
}

private const val UPDATE_POLL_MS = 60 * 60_000L
