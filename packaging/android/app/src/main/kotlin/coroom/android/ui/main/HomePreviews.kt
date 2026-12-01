package coroom.android.ui.main

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import coroom.android.ui.preview.FakeData
import coroom.android.ui.theme.CoroomTheme

internal val PANE_GAP = 24.dp

internal val JOIN_ROW_MIN_WIDTH = 520.dp

@Preview(name = "Home", widthDp = 390, heightDp = 844)
@Composable
private fun HomePreview() {
    CoroomTheme(dynamicColor = false, darkTheme = false) {
        Box(Modifier.background(MaterialTheme.colorScheme.background)) {
            HomeScreen(FakeData.mainState, PaddingValues(), { _, _ -> }, {}, {}, {})
        }
    }
}

@Preview(name = "Home, dark theme", widthDp = 390, heightDp = 844)
@Composable
private fun HomeDarkPreview() {
    CoroomTheme(dynamicColor = false, darkTheme = true) {
        Box(Modifier.background(MaterialTheme.colorScheme.background)) {
            HomeScreen(FakeData.mainState, PaddingValues(), { _, _ -> }, {}, {}, {})
        }
    }
}

@Preview(name = "Home, expanded width", widthDp = 1100, heightDp = 700)
@Composable
private fun HomeWidePreview() {
    CoroomTheme(dynamicColor = false) {
        Box(Modifier.background(MaterialTheme.colorScheme.background)) {
            HomeScreen(FakeData.mainState, PaddingValues(), { _, _ -> }, {}, {}, {})
        }
    }
}

@Preview(name = "Home without friends", widthDp = 390, heightDp = 844)
@Composable
private fun HomeEmptyPreview() {
    CoroomTheme(dynamicColor = false) {
        Box(Modifier.background(MaterialTheme.colorScheme.background)) {
            HomeScreen(FakeData.emptyState, PaddingValues(), { _, _ -> }, {}, {}, {})
        }
    }
}
