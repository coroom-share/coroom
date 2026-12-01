use std::ops::Range;
use std::time::{Duration, Instant};

use super::*;

mod burst;
mod congestion;
mod growth;
mod limits;
mod loss;
mod probe;

const TICK: Duration = Duration::from_millis(50);

fn bytes_per_tick(kbps: u32) -> u64 {
    u64::from(kbps) * 1000 / 8 * TICK.as_millis() as u64 / 1000
}

fn run_with_usage(
    controller: &mut RateController,
    start: Instant,
    ticks: Range<u32>,
    owd_ms: impl Fn(u32) -> i64,
    loss: f64,
    usage: f64,
) -> Vec<u32> {
    ticks
        .map(|tick| {
            let owd = owd_ms(tick) * 1000;
            let sent = (bytes_per_tick(controller.target_kbps()) as f64 * usage) as u64;
            let received = (sent as f64 * (1.0 - loss)) as u64;
            controller.update(
                start + TICK * tick,
                RateInput {
                    owd_us: &[owd, owd + 300, owd - 200],
                    loss_fraction: loss,
                    sent_objects: 10,
                    ecn_ce: 0,
                    received_bytes: received,
                    sent_bytes: sent,
                },
            )
        })
        .collect()
}

fn run(
    controller: &mut RateController,
    start: Instant,
    ticks: Range<u32>,
    owd_ms: impl Fn(u32) -> i64,
    loss: f64,
) -> Vec<u32> {
    run_with_usage(controller, start, ticks, owd_ms, loss, 1.0)
}

fn simulate(
    controller: &mut RateController,
    start: Instant,
    ticks: Range<u32>,
    link: impl Fn(u32) -> f64,
    target: &mut u32,
) -> Vec<(u32, f64)> {
    let mut out = Vec::new();
    for tick in ticks {
        let now = start + TICK * tick;
        let link = link(tick);
        let natural = f64::from(*target) / 0.3;
        controller.note_pace(natural as u32);
        let mut collateral = 0.0;
        if let Some(pace) = controller.probe_due(now) {
            let pace_f = f64::from(pace);
            let left = (link - f64::from(*target)).max(1.0);
            let (kbps, lost) = if pace_f <= left {
                (pace, 0)
            } else {
                collateral = 0.05;
                (left as u32, (64.0 * (1.0 - left / pace_f)).round() as u16)
            };
            controller.on_probe(now, pace, Some(kbps), lost, 64);
        }
        let pace = controller
            .burst_cap_kbps()
            .map_or(natural, |cap| natural.min(f64::from(cap)));
        let rate_loss = (1.0 - link / pace).max(0.0);
        let loss = (rate_loss + collateral).min(1.0);
        let sent = *target * 50 / 8;
        *target = controller.update(
            now,
            RateInput {
                owd_us: &[20_000],
                loss_fraction: loss,
                sent_objects: 100,
                ecn_ce: 0,
                received_bytes: (f64::from(sent) * (1.0 - loss)) as u64,
                sent_bytes: u64::from(sent),
            },
        );
        out.push((*target, loss));
    }
    out
}

fn startup_probes(controller: &mut RateController, now: Instant, link: f64) {
    for pace in [12_500u32, 25_000, 50_000, 100_000] {
        let pace_f = f64::from(pace);
        let (kbps, lost) = if pace_f <= link {
            (pace, 0)
        } else {
            (link as u32, (64.0 * (1.0 - link / pace_f)).round() as u16)
        };
        controller.on_probe(now, pace, Some(kbps), lost, 64);
    }
}

fn xorshift(mut seed: u64) -> impl FnMut() -> u64 {
    move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    }
}
