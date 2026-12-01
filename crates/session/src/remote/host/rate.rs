use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use coroom_transport::proto::control::ControlMessage;
use tracing::debug;

use super::ctx::HostCtx;
use crate::GuestId;
use crate::remote::{RATE_PERIOD, lock};
use crate::stats::StatsWindow;

const INPUT_REPORT_TICKS: u32 = 10;

fn send_input_reports(ctx: &HostCtx, sent: &mut BTreeMap<GuestId, (u64, u64)>) {
    let clamp = |us: u64| u32::try_from(us).unwrap_or(u32::MAX);
    let reports: Vec<(GuestId, ControlMessage, (u64, u64))> = lock(&ctx.core.guests)
        .values()
        .filter(|status| status.input.applied + status.input.dropped > 0)
        .map(|status| {
            let input = status.input;
            (
                status.guest,
                ControlMessage::InputReport {
                    samples: u32::try_from(input.samples).unwrap_or(u32::MAX),
                    p50_us: clamp(input.p50_us),
                    p95_us: clamp(input.p95_us),
                    applied: input.applied,
                    dropped: input.dropped,
                    queue_p50_us: clamp(input.queue_p50_us),
                    network_p50_us: clamp(input.network_p50_us),
                    inject_p50_us: clamp(input.inject_p50_us),
                    repaired: input.repaired,
                },
                (input.applied, input.dropped),
            )
        })
        .collect();
    let controls = lock(&ctx.links).guest_controls();
    for (guest, message, counts) in reports {
        if sent.get(&guest) == Some(&counts) {
            continue;
        }
        if let Some((_, control)) = controls.iter().find(|(id, _)| *id == guest)
            && control.send(&message).is_ok()
        {
            sent.insert(guest, counts);
        }
    }
}

pub(super) async fn rate_loop(ctx: Arc<HostCtx>) {
    let mut tick = tokio::time::interval(RATE_PERIOD);
    let mut ticks = 0u32;
    let mut reported = BTreeMap::new();
    let mut stats = StatsWindow::new(&ctx.core.shared.counters, &ctx.core.ledger);
    loop {
        tick.tick().await;
        if ctx.core.ended() {
            break;
        }
        if stats.due() && ctx.encode.active.load(Ordering::Acquire) {
            let target = ctx.encode.bitrate_kbps.load(Ordering::Acquire);
            let line = stats.host_line(&ctx.core.shared.counters, &ctx.core.ledger, target);
            tracing::info!(target: "coroom::stats", "{line}");
        }
        ticks = ticks.wrapping_add(1);
        if ticks.is_multiple_of(INPUT_REPORT_TICKS) {
            send_input_reports(&ctx, &mut reported);
        }
        let (min, controls, status) = {
            let links = lock(&ctx.links);
            (links.min_target(), links.controls(), links.status())
        };
        if let Some(target) = min {
            let previous = ctx.encode.bitrate_kbps.swap(target, Ordering::AcqRel);
            if previous != target {
                debug!(kbps = target, "encoder bitrate");
                for control in &controls {
                    let _ = control.send(&ControlMessage::TargetBitrate { kbps: target });
                }
            }
        }
        let mut guests = lock(&ctx.core.guests);
        for link in status {
            if let Some(entry) = guests.get_mut(&link.guest) {
                entry.path = Some(link.path);
                entry.remote = Some(link.remote);
                entry.rtt_ms = Some(link.rtt_ms);
                entry.target_kbps = link.target_kbps;
            }
        }
    }
}
