package coroom.android.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.sp

private val Base = Typography()

val CoroomTypography = Typography(
    headlineLarge = Base.headlineLarge.copy(fontWeight = FontWeight.SemiBold),
    headlineMedium = Base.headlineMedium.copy(fontWeight = FontWeight.SemiBold),
    headlineSmall = Base.headlineSmall.copy(fontWeight = FontWeight.SemiBold),
    titleLarge = Base.titleLarge.copy(fontWeight = FontWeight.SemiBold),
    titleMedium = Base.titleMedium.copy(fontWeight = FontWeight.SemiBold),
    titleSmall = Base.titleSmall.copy(fontWeight = FontWeight.SemiBold),
    labelLarge = Base.labelLarge.copy(fontWeight = FontWeight.SemiBold),
    labelMedium = Base.labelMedium.copy(fontWeight = FontWeight.SemiBold),
    labelSmall = Base.labelSmall.copy(fontWeight = FontWeight.SemiBold),
)

private const val TABULAR_FIGURES = "tnum"

object CoroomText {
    private val scale = CoroomTypography

    val wordmark = scale.titleLarge

    val screenTitle = scale.headlineMedium

    val greeting = scale.headlineMedium

    val cardTitle = scale.titleLarge

    val section = scale.titleSmall

    val itemTitle = scale.titleMedium

    val itemBody = scale.bodyLarge

    val supporting = scale.bodyMedium

    val pill = scale.labelLarge.copy(
        fontFeatureSettings = TABULAR_FIGURES,
        lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
    )

    val label = scale.bodySmall

    val author = scale.labelMedium

    val body = scale.bodyLarge

    val button = scale.labelLarge

    val signage = scale.headlineSmall.copy(fontFeatureSettings = TABULAR_FIGURES)

    val signageSmall = scale.titleMedium.copy(
        fontWeight = FontWeight.SemiBold,
        fontFeatureSettings = TABULAR_FIGURES,
    )

    val roomCode = signage.copy(letterSpacing = 3.sp)

    val metric = scale.titleLarge.copy(fontFeatureSettings = TABULAR_FIGURES)

    val figure = scale.bodyMedium.copy(fontFeatureSettings = TABULAR_FIGURES)

    val mono = scale.bodyMedium.copy(fontFamily = FontFamily.Monospace)
}
