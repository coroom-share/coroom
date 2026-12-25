package coroom.android.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.material3.ripple
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics

internal fun Modifier.pressable(description: String, shape: Shape, clickLabel: String? = null, onClick: () -> Unit): Modifier =
    clip(shape)
        .clickable(
            interactionSource = null,
            indication = ripple(focusRingShape = shape),
            onClickLabel = clickLabel,
            role = Role.Button,
            onClick = onClick,
        )
        .semantics { contentDescription = description }
