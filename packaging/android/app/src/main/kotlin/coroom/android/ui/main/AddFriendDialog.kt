package coroom.android.ui.main

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.LabeledField
import coroom.android.ui.preview.FakeData
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun AddFriendDialog(onDismiss: () -> Unit, onAdd: (String) -> Unit) {
    var username by rememberSaveable { mutableStateOf("") }
    val valid = username.trim().removePrefix("@").isNotEmpty()
    AlertDialog(
        onDismissRequest = onDismiss,
        icon = { CoroomIcon(R.drawable.ic_user_plus, contentDescription = null, tint = MaterialTheme.colorScheme.primary) },
        title = { Text(stringResource(R.string.friends_add_title)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(stringResource(R.string.friends_add_body), style = CoroomText.supporting)
                LabeledField(
                    label = stringResource(R.string.login_username),
                    value = username,
                    onValueChange = { username = it },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii, imeAction = ImeAction.Send),
                    onImeAction = { if (valid) onAdd(username) },
                )
            }
        },
        confirmButton = {
            TextButton(onClick = { onAdd(username) }, enabled = valid) { Text(stringResource(R.string.friends_add_send)) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) } },
    )
}

@Preview(name = "Friends", widthDp = 390, heightDp = 844)
@Composable
private fun FriendsPreview() {
    CoroomTheme(dynamicColor = false) {
        Box(Modifier.background(MaterialTheme.colorScheme.background).size(390.dp, 844.dp)) {
            FriendsScreen(FakeData.mainState, PaddingValues(), {}, {}, {}, {}, {}, {})
        }
    }
}

@Preview(name = "Friends empty", widthDp = 390, heightDp = 844)
@Composable
private fun FriendsEmptyPreview() {
    CoroomTheme(dynamicColor = false) {
        Box(Modifier.background(MaterialTheme.colorScheme.background).size(390.dp, 844.dp)) {
            FriendsScreen(FakeData.emptyState, PaddingValues(), {}, {}, {}, {}, {}, {})
        }
    }
}
