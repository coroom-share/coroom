package coroom.android.ui.main

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.RoomCode
import coroom.android.ui.components.LabeledField
import coroom.android.ui.components.PrimaryButton
import coroom.android.ui.components.RoomCodeGrouping
import coroom.android.ui.components.TonalCard
import coroom.android.ui.theme.CoroomText

@Composable
internal fun JoinCard(
    code: String,
    onCode: (String) -> Unit,
    onJoin: () -> Unit,
    stacked: Boolean,
    error: String? = null,
    onOpenDiagnostics: (() -> Unit)? = null,
) {
    val colors = MaterialTheme.colorScheme
    val valid = RoomCode.isValid(code)
    TonalCard(contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 18.dp, bottom = 16.dp)) {
        Text(stringResource(R.string.home_join_title), style = CoroomText.cardTitle, color = colors.onSurface)
        Spacer(Modifier.height(12.dp))
        if (stacked) {
            JoinCodeField(code, onCode, valid, onJoin, modifier = Modifier.fillMaxWidth())
            Spacer(Modifier.height(8.dp))
            PrimaryButton(
                text = stringResource(R.string.action_join),
                onClick = onJoin,
                enabled = valid,
                icon = R.drawable.ic_log_in,
                modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp),
            )
        } else {
            Row(modifier = Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                JoinCodeField(code, onCode, valid, onJoin, modifier = Modifier.weight(1f))
                PrimaryButton(
                    text = stringResource(R.string.action_join),
                    onClick = onJoin,
                    enabled = valid,
                    icon = R.drawable.ic_log_in,
                    modifier = Modifier.fillMaxHeight().padding(top = FIELD_LABEL_INSET),
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        if (error != null) {
            Text(
                error,
                style = CoroomText.supporting,
                color = colors.error,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        } else {
            Text(stringResource(R.string.home_join_hint), style = CoroomText.supporting, color = colors.onSurfaceVariant)
        }
        onOpenDiagnostics?.let { PendingLine(onOpen = it) }
    }
}

@Composable
private fun JoinCodeField(
    code: String,
    onCode: (String) -> Unit,
    valid: Boolean,
    onJoin: () -> Unit,
    modifier: Modifier = Modifier,
) {
    LabeledField(
        label = stringResource(R.string.home_join_code),
        value = code,
        onValueChange = onCode,
        textStyle = CoroomText.roomCode,
        placeholder = stringResource(R.string.home_join_placeholder),
        modifier = modifier,
        keyboardOptions = KeyboardOptions(
            capitalization = KeyboardCapitalization.Characters,
            keyboardType = KeyboardType.Ascii,
            autoCorrectEnabled = false,
            imeAction = ImeAction.Go,
        ),
        onImeAction = { if (valid) onJoin() },
        outputTransformation = RoomCodeGrouping,
        placeholderStyle = MaterialTheme.typography.bodyLarge,
    )
}
