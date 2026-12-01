package coroom.android.ui.main

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.navigation.NavHostController
import androidx.navigation.compose.currentBackStackEntryAsState
import coroom.android.R
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun SideRail(nav: NavHostController, requests: Int, insets: WindowInsets) {
    val entry by nav.currentBackStackEntryAsState()
    val destination = entry?.destination
    val colors = MaterialTheme.colorScheme
    NavigationRail(
        containerColor = CoroomTheme.navigationContainer,
        header = {
            CoroomIcon(
                R.drawable.ic_radio,
                contentDescription = null,
                modifier = Modifier.padding(vertical = 12.dp),
                tint = colors.primary,
                size = 28.dp,
            )
        },
        windowInsets = insets,
    ) {
        Tabs.forEach { tab ->
            NavigationRailItem(
                selected = destination.isOn(tab),
                onClick = { nav.selectTab(tab.route) },
                icon = { TabIcon(tab, requests) },
                label = { Text(stringResource(tab.label)) },
                colors = NavigationRailItemDefaults.colors(
                    indicatorColor = colors.primaryContainer,
                    selectedIconColor = colors.onPrimaryContainer,
                    selectedTextColor = colors.onSurface,
                    unselectedIconColor = colors.onSurfaceVariant,
                    unselectedTextColor = colors.onSurfaceVariant,
                ),
            )
        }
    }
}
