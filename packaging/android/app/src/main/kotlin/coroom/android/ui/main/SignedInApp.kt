package coroom.android.ui.main

import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.navigation.NavDestination
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavDestination.Companion.hierarchy
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import coroom.android.R
import coroom.android.platform.LogShare
import coroom.android.ui.UiText
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.theme.CoroomTheme

@Composable
internal fun SignedInApp(main: MainViewModel, state: MainUiState, onEnableNotifications: () -> Unit) {
    val nav = rememberNavController()
    val snackbar = remember { SnackbarHostState() }
    val context = LocalContext.current

    LaunchedEffect(main) {
        main.messages.collect { snackbar.showSnackbar(it.resolve(context)) }
    }
    LaunchedEffect(main) {
        main.logShares.collect { paths ->
            val chooser = LogShare.chooser(context, paths)
            val shown = chooser != null && runCatching { context.startActivity(chooser) }.isSuccess
            if (!shown) {
                snackbar.showSnackbar(
                    UiText.res(if (chooser == null) R.string.log_share_empty else R.string.log_share_failed).resolve(context),
                )
            }
        }
    }
    LifecycleResumeEffect(main) {
        main.refreshFriends()
        onPauseOrDispose { }
    }

    val requests = state.friends.list?.incoming?.size ?: 0
    BoxWithConstraints(modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        val useRail = maxWidth >= RAIL_MIN_WIDTH
        val insets = WindowInsets.systemBars.union(WindowInsets.displayCutout)
        Row(modifier = Modifier.fillMaxSize()) {
            if (useRail) {
                SideRail(nav, requests, insets.only(WindowInsetsSides.Vertical + WindowInsetsSides.Start))
            }
            Scaffold(
                modifier = if (useRail) {
                    Modifier.weight(1f).consumeWindowInsets(insets.only(WindowInsetsSides.Start))
                } else {
                    Modifier.weight(1f)
                },
                snackbarHost = { SnackbarHost(snackbar) },
                bottomBar = { if (!useRail) BottomBar(nav, requests) },
                containerColor = MaterialTheme.colorScheme.background,
                contentWindowInsets = insets,
            ) { padding ->
                NavHost(
                    navController = nav,
                    startDestination = HomeRoute,
                    enterTransition = { fadeIn() },
                    exitTransition = { fadeOut() },
                ) {
                    composable<HomeRoute> {
                        HomeScreen(
                            state = state,
                            contentPadding = padding,
                            onJoin = main::join,
                            onAskToJoin = main::askToJoin,
                            onOpenAccount = { nav.selectTab(SettingsRoute) },
                            onOpenFriends = { nav.selectTab(FriendsRoute) },
                            updates = main.updateActions,
                            onOpenDiagnostics = {
                                main.openDiagnostics()
                                nav.selectTab(SettingsRoute)
                            },
                        )
                    }
                    composable<FriendsRoute> {
                        FriendsScreen(
                            state = state,
                            contentPadding = padding,
                            onRefresh = main::refreshFriends,
                            onAskToJoin = main::askToJoin,
                            onAccept = main::acceptRequest,
                            onDecline = main::declineRequest,
                            onRemove = main::removeFriend,
                            onAdd = main::requestFriend,
                        )
                    }
                    composable<SettingsRoute> {
                        SettingsScreen(
                            state = state,
                            contentPadding = padding,
                            onTouchMode = main::setTouchMode,
                            onGameVolume = main::setGameVolume,
                            onJoinMuted = main::setJoinMuted,
                            onNotify = main::setNotifyInvitations,
                            onEnableNotifications = onEnableNotifications,
                            onLogout = main::logout,
                            onShareLog = main::shareLog,
                            updates = main.updateActions,
                            checks = ChecksActions(main::checkReadiness, main::diagnosticsFocused),
                        )
                    }
                }
            }
        }
    }
}

private val RAIL_MIN_WIDTH = 840.dp

internal fun NavHostController.selectTab(route: Any) {
    navigate(route) {
        popUpTo(graph.findStartDestination().id) { saveState = true }
        launchSingleTop = true
        restoreState = true
    }
}

internal fun NavDestination?.isOn(tab: Tab): Boolean =
    this?.hierarchy?.any { it.hasRoute(tab.route::class) } == true

@Composable
internal fun TabIcon(tab: Tab, requests: Int) {
    if (tab.route == FriendsRoute && requests > 0) {
        BadgedBox(badge = { Badge { Text(requests.toString()) } }) {
            CoroomIcon(tab.icon, contentDescription = null, tint = LocalContentColor.current)
        }
    } else {
        CoroomIcon(tab.icon, contentDescription = null, tint = LocalContentColor.current)
    }
}

@Composable
private fun BottomBar(nav: NavHostController, requests: Int) {
    val entry by nav.currentBackStackEntryAsState()
    val destination = entry?.destination
    val colors = MaterialTheme.colorScheme
    NavigationBar(containerColor = CoroomTheme.navigationContainer) {
        Tabs.forEach { tab ->
            NavigationBarItem(
                selected = destination.isOn(tab),
                onClick = { nav.selectTab(tab.route) },
                icon = { TabIcon(tab, requests) },
                label = { Text(stringResource(tab.label)) },
                colors = NavigationBarItemDefaults.colors(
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
