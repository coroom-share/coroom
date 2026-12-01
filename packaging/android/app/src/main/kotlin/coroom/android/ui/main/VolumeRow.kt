package coroom.android.ui.main

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.ui.preview.FakeData
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme
import kotlin.math.roundToInt

@Composable
internal fun VolumeRow(volume: Int, onVolume: (Int) -> Unit) {
    var dragging by remember { mutableStateOf(false) }
    val slider = remember { SliderState(volume.toFloat(), 0, 0f..200f) }
    if (!dragging && slider.value.roundToInt() != volume) slider.value = volume.toFloat()
    Column(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            stringResource(R.string.settings_volume, slider.value.roundToInt()),
            style = CoroomText.itemBody,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Slider(
            state = slider,
            onValueChange = {
                dragging = true
                slider.value = (it / 5f).roundToInt() * 5f
            },
            onValueChangeFinished = {
                dragging = false
                onVolume(slider.value.roundToInt())
            },
        )
    }
}

@Composable
internal fun LicensesDialog(onDismiss: () -> Unit) {
    val resources = LocalResources.current
    val inPreview = LocalInspectionMode.current
    val lucide = remember {
        if (inPreview) "" else resources.openRawResource(R.raw.lucide_license).bufferedReader().use { it.readText() }
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.licenses_title)) },
        text = {
            Column(modifier = Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(stringResource(R.string.licenses_app), style = CoroomText.supporting)
                Text(stringResource(R.string.licenses_lucide), style = CoroomText.section)
                Box(
                    Modifier
                        .background(MaterialTheme.colorScheme.surfaceContainerHighest, MaterialTheme.shapes.small)
                        .padding(10.dp),
                ) {
                    Text(lucide, style = CoroomText.mono)
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_close)) } },
    )
}

@Preview(name = "Settings", widthDp = 390, heightDp = 844)
@Composable
private fun SettingsPreview() {
    CoroomTheme(dynamicColor = false) {
        Box(Modifier.background(MaterialTheme.colorScheme.background)) {
            SettingsScreen(FakeData.mainState, PaddingValues(), {}, {}, {}, {}, {}, {}, {})
        }
    }
}
