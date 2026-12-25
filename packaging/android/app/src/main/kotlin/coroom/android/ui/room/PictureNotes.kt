package coroom.android.ui.room

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun ProgressRing(fraction: Float?, @DrawableRes icon: Int?, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    Box(
        modifier = modifier.size(48.dp).background(CoroomTheme.colors.overlayStrong, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (fraction != null) {
            CircularProgressIndicator(
                progress = { fraction },
                modifier = Modifier.size(40.dp).clearAndSetSemantics { },
                color = colors.primary,
                strokeWidth = 3.dp,
                trackColor = colors.onSurface.copy(alpha = TRACK),
                gapSize = 0.dp,
            )
        }
        if (icon != null) CoroomIcon(icon, contentDescription = null, tint = colors.onSurface, size = 18.dp)
    }
}

@Composable
internal fun PictureFailure(text: String, own: Boolean, actions: @Composable () -> Unit) {
    val color = if (own) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.error
    Row(
        modifier = Modifier.padding(top = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        CoroomIcon(R.drawable.ic_circle_alert, contentDescription = null, tint = color, size = 14.dp)
        Text(
            text = text,
            style = CoroomText.label,
            color = color,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        )
    }
    FlowRow(modifier = Modifier.offset(x = -BUTTON_PADDING)) { actions() }
}

@Composable
internal fun NoteButton(text: String, own: Boolean, onClick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    TextButton(
        onClick = onClick,
        colors = ButtonDefaults.textButtonColors(contentColor = if (own) colors.onPrimaryContainer else colors.primary),
        contentPadding = PaddingValues(horizontal = BUTTON_PADDING),
    ) { Text(text) }
}

private const val TRACK = 0.2f

private val BUTTON_PADDING = 12.dp
