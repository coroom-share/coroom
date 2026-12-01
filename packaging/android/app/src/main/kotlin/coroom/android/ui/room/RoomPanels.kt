package coroom.android.ui.room

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import coroom.android.R
import coroom.android.platform.NetworkKind
import coroom.android.ui.components.SeatOccupant
import coroom.android.ui.components.SeatRow
import coroom.android.ui.theme.CoroomText
import coroom.android.ui.theme.CoroomTheme
import java.util.Locale

fun formatNumber(value: Double, decimals: Int): String =
    String.format(Locale.getDefault(Locale.Category.FORMAT), "%.${decimals}f", value)

@Composable
fun roomSeats(state: RoomUiState): List<SeatOccupant> {
    val extra = CoroomTheme.colors
    val ownLamp = when {
        state.reconnecting != null -> extra.cautionDot
        state.shownRelayed == true -> extra.cautionDot
        state.shownRelayed == false -> extra.successDot
        else -> null
    }
    val host = stringResource(R.string.seat_host)
    val you = stringResource(R.string.seat_you)
    return state.members.sortedBy { it.guest }.map { member ->
        SeatOccupant(
            name = member.name,
            seed = member.user,
            user = member.user,
            avatar = member.avatar,
            lamp = if (member.you) ownLamp else null,
            role = when {
                member.you -> you
                member.guest == 0 -> host
                else -> null
            },
        )
    }
}

@Composable
fun ConnectionPanel(state: RoomUiState, onClose: () -> Unit, onShareLog: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val stats = state.stats
    val none = stringResource(R.string.no_value)
    fun ms(value: Double?) = value?.let { formatNumber(it, if (it < 10) 1 else 0) }
    SidePanel(
        title = stringResource(R.string.connection_title),
        width = 360.dp,
        closeDescription = stringResource(R.string.action_close),
        onClose = onClose,
    ) {
        Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(IntrinsicSize.Min)
                    .clip(MaterialTheme.shapes.medium)
                    .background(colors.surfaceContainerHigh),
            ) {
                Metric(
                    stringResource(R.string.connection_rtt),
                    ms(state.shownRttMs)?.let { stringResource(R.string.unit_ms, it) } ?: none,
                    Modifier.weight(1f),
                )
                VerticalDivider(modifier = Modifier.fillMaxHeight().padding(vertical = 10.dp), color = colors.outlineVariant)
                Metric(
                    stringResource(R.string.connection_e2e),
                    ms(stats?.latencyMs)?.let { stringResource(R.string.unit_ms, it) } ?: none,
                    Modifier.weight(1f),
                )
                VerticalDivider(modifier = Modifier.fillMaxHeight().padding(vertical = 10.dp), color = colors.outlineVariant)
                Metric(
                    stringResource(R.string.connection_loss),
                    stats?.lossPercent?.let { stringResource(R.string.unit_percent, formatNumber(it, 1)) } ?: none,
                    Modifier.weight(1f),
                )
            }
            Column(
                modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                if (state.members.isNotEmpty()) {
                    PanelSection(stringResource(R.string.room_seats))
                    SeatRow(
                        occupants = roomSeats(state),
                        modifier = Modifier.padding(top = 4.dp, bottom = 2.dp),
                        lampRing = colors.surfaceContainer,
                    )
                }
                PanelSection(stringResource(R.string.connection_video))
                StatRow(stringResource(R.string.connection_fps), stats?.fps?.let { formatNumber(it, 0) } ?: none)
                StatRow(
                    stringResource(R.string.connection_bitrate),
                    stats?.kbps?.takeIf { state.problem == null }
                        ?.let { stringResource(R.string.unit_mbits, formatNumber(it / 1000.0, 1)) } ?: none,
                )
                stats?.targetKbps?.let {
                    StatRow(stringResource(R.string.connection_target), stringResource(R.string.unit_mbits, formatNumber(it / 1000.0, 1)))
                }
                StatRow(
                    stringResource(R.string.connection_decoder),
                    state.codecDetail?.takeIf { it.isNotBlank() } ?: state.codec ?: none,
                )
                val p50 = ms(stats?.latencyMs)
                val p95 = ms(stats?.latencyP95Ms)
                if (p50 != null && p95 != null) {
                    StatRow(stringResource(R.string.connection_latency_pair), stringResource(R.string.unit_ms_pair, p50, p95))
                }
                PanelSection(stringResource(R.string.connection_link))
                RouteRow(state.shownRelayed)
                StatRow(stringResource(R.string.connection_network), networkText(state.network))
                PanelSection(stringResource(R.string.connection_input))
                StatRow(stringResource(R.string.connection_permissions), permissionsText(state.permissions))
                state.pad?.let { PadRow(it) }
                state.safetyNumber?.let {
                    PanelSection(stringResource(R.string.connection_security))
                    Text(stringResource(R.string.connection_safety_number), style = CoroomText.supporting, color = colors.onSurfaceVariant)
                    Text(it, style = CoroomText.mono, color = colors.onSurface)
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = stringResource(R.string.connection_footer),
                    style = CoroomText.label,
                    color = colors.onSurfaceVariant,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = onShareLog) { Text(stringResource(R.string.settings_log)) }
            }
        }
    }
}

@Composable
private fun networkText(kind: NetworkKind): String = when (kind) {
    is NetworkKind.Wifi -> kind.bandGhz?.let { stringResource(R.string.network_wifi_band, it) } ?: stringResource(R.string.network_wifi)
    NetworkKind.Cellular -> stringResource(R.string.network_cellular)
    NetworkKind.Ethernet -> stringResource(R.string.network_ethernet)
    NetworkKind.Vpn -> stringResource(R.string.network_vpn)
    NetworkKind.None -> stringResource(R.string.network_none)
    NetworkKind.Unknown -> stringResource(R.string.no_value)
}

@Composable
private fun permissionsText(permissions: InputPermissions?): String = when {
    permissions == null -> stringResource(R.string.no_value)
    permissions.gamepadSlot != null && permissions.keyboardMouse ->
        stringResource(R.string.permissions_all_long, permissions.gamepadSlot)
    permissions.gamepadSlot != null -> stringResource(R.string.permissions_pad_long, permissions.gamepadSlot)
    permissions.keyboardMouse -> stringResource(R.string.permissions_keyboard_long)
    else -> stringResource(R.string.permissions_watch_long)
}

@Composable
private fun PadRow(pad: PadInfo) {
    val colors = MaterialTheme.colorScheme
    val text = when {
        pad.host == "failed" -> stringResource(R.string.pad_failed)
        pad.host == "paused" -> stringResource(R.string.pad_paused)
        pad.pad == null && pad.connected == 0 -> stringResource(R.string.pad_none, pad.slot)
        pad.pad == null -> stringResource(R.string.pad_not_sent)
        pad.raw == null -> stringResource(R.string.pad_waiting, pad.pad)
        pad.raw -> stringResource(R.string.pad_raw, pad.pad)
        pad.note != null -> stringResource(R.string.pad_converted_because, pad.pad, pad.note)
        else -> stringResource(R.string.pad_converted, pad.pad)
    }
    Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(stringResource(R.string.connection_pad), style = CoroomText.supporting, color = colors.onSurfaceVariant)
        Text(text, style = CoroomText.supporting, color = if (pad.broken) colors.error else colors.onSurface)
    }
}
