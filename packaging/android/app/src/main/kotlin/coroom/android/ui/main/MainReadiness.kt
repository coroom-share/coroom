package coroom.android.ui.main

import androidx.lifecycle.viewModelScope
import coroom.android.bridge.guestReadiness
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

fun MainViewModel.checkReadiness() {
    if (_state.value.phase != MainPhase.SignedIn) return
    _state.update { it.copy(readiness = null) }
    viewModelScope.launch {
        val unreadable = _state.value.pads.count { !it.readable }
        val rows = runCatching { repository.guestReadiness(unreadable) }.getOrDefault(emptyList())
        _state.update { it.copy(readiness = rows) }
    }
}

fun MainViewModel.openDiagnostics() {
    _state.update { it.copy(focusDiagnostics = true) }
}

fun MainViewModel.diagnosticsFocused() {
    _state.update { it.copy(focusDiagnostics = false) }
}
