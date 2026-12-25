package coroom.android.ui.room

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.bridge.Member
import coroom.android.ui.components.CoroomIcon
import coroom.android.ui.components.Picture
import coroom.android.ui.components.TonalButton
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

@Composable
internal fun ImageViewer(state: RoomUiState, actions: ChatActions) {
    val shown = state.viewable
    val focus = remember { FocusRequester() }
    val first = remember { shown.indexOfFirst { it.image.id == state.viewing }.coerceAtLeast(0) }
    val pager = rememberPagerState(initialPage = first) { shown.size }
    val scope = rememberCoroutineScope()
    val turn = { by: Int ->
        val page = pager.targetPage + by
        if (page in shown.indices) scope.launch { pager.animateScrollToPage(page) }
    }
    LaunchedEffect(Unit) { focus.requestFocus() }
    LaunchedEffect(shown.isEmpty()) { if (shown.isEmpty()) actions.onView(null) }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(CoroomTheme.colors.videoBackdrop.copy(alpha = BACKDROP))
            .pointerInput(Unit) { detectTapGestures { } }
            .focusRequester(focus)
            .focusable()
            .onKeyEvent { event ->
                if (event.type != KeyEventType.KeyDown) return@onKeyEvent false
                when (event.key) {
                    Key.Escape -> actions.onView(null)
                    Key.DirectionLeft -> turn(-1)
                    Key.DirectionRight -> turn(1)
                    else -> return@onKeyEvent false
                }
                true
            }
            .windowInsetsPadding(WindowInsets.displayCutout),
    ) {
        shown.getOrNull(pager.currentPage)?.let { current ->
            ViewerBar(current, state.members.firstOrNull { it.guest == current.message.guest }, actions)
        }
        Pages(shown, pager, turn)
    }
}

@Composable
private fun ViewerBar(current: ShownImage, author: Member?, actions: ChatActions) {
    val colors = MaterialTheme.colorScheme
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = 14.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        ChatSeat(current.message, author)
        Row(
            modifier = Modifier.weight(1f).semantics(mergeDescendants = true) { },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = current.message.shownName(),
                style = CoroomText.itemTitle,
                color = colors.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            Text(
                text = clock(current.message.atUnixMs),
                style = CoroomText.supporting,
                color = colors.onSurfaceVariant,
                maxLines = 1,
            )
        }
        TonalButton(
            text = stringResource(R.string.image_save),
            onClick = { actions.onSave(current) },
            icon = R.drawable.ic_download,
        )
        IconButton(onClick = { actions.onView(null) }) {
            CoroomIcon(R.drawable.ic_x, contentDescription = stringResource(R.string.action_close), tint = colors.onSurface)
        }
    }
}

@Composable
private fun Pages(shown: List<ShownImage>, pager: PagerState, turn: (Int) -> Unit) {
    Box(modifier = Modifier.fillMaxSize().padding(bottom = 12.dp)) {
        HorizontalPager(
            state = pager,
            modifier = Modifier.fillMaxSize(),
            key = { shown[it].image.id },
        ) { page ->
            val (message, image) = shown[page]
            val description = imageDescription(message)
            var broken by remember(image.id) { mutableStateOf(false) }
            BoxWithConstraints(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                val fit = min(constraints.maxWidth.toFloat() / image.width, constraints.maxHeight.toFloat() / image.height)
                Picture(
                    image = image,
                    side = (max(image.width, image.height) * min(fit, 1f)).roundToInt(),
                    decoded = true,
                    playing = page == pager.settledPage,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize().semantics { contentDescription = description },
                    onBroken = { broken = true },
                )
                if (broken) {
                    Text(
                        text = stringResource(R.string.chat_image_not_loaded),
                        style = CoroomText.body,
                        color = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier
                            .background(CoroomTheme.colors.overlayStrong, MaterialTheme.shapes.extraLarge)
                            .padding(horizontal = 18.dp, vertical = 10.dp),
                    )
                }
            }
        }
        if (pager.currentPage > 0) {
            Turn(R.drawable.ic_chevron_left, stringResource(R.string.image_previous), Modifier.align(Alignment.CenterStart)) { turn(-1) }
        }
        if (pager.currentPage < shown.lastIndex) {
            Turn(R.drawable.ic_chevron_right, stringResource(R.string.image_next), Modifier.align(Alignment.CenterEnd)) { turn(1) }
        }
    }
}

@Composable
private fun Turn(@DrawableRes icon: Int, description: String, modifier: Modifier, onClick: () -> Unit) {
    IconButton(onClick = onClick, modifier = modifier.padding(horizontal = 6.dp).background(CoroomTheme.colors.overlay, CircleShape)) {
        CoroomIcon(icon, contentDescription = description, tint = MaterialTheme.colorScheme.onSurface)
    }
}

private const val BACKDROP = 0.94f
