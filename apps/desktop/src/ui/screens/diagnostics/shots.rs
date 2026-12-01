use std::time::{Duration, Instant};

use coroom_session::GuestId;
use coroom_session::latency::{LatencyLedger, LinkSummary, Stage};
use coroom_session::remote::{CandidateOutcome, CandidateReport, SessionEvent};
use coroom_transport::DirectAttempt;
use coroom_transport::nat::{Mapping, MappingOutcome, MappingProtocol, MappingReport};
use coroom_transport::quic::Path;

use super::Msg;
use crate::ui::app::{App, Event, Message};
use crate::ui::shots::{Builder, sample_doctor};

mod scenes;

pub(crate) use scenes::*;

pub(crate) fn candidate(addr: &str, outcome: CandidateOutcome) -> CandidateReport {
    let addr = addr.parse().expect("address");
    CandidateReport {
        addr,
        class: coroom_transport::connect::candidate_class(addr),
        outcome,
    }
}

pub(crate) fn failed_candidates() -> Vec<CandidateReport> {
    vec![
        candidate("[2001:db8::10]:50432", CandidateOutcome::Cancelled),
        candidate("198.51.100.7:50432", CandidateOutcome::NoResponse),
        candidate("100.64.12.9:50432", CandidateOutcome::NoResponse),
        candidate(
            "192.168.1.20:50432",
            CandidateOutcome::Failed("red inalcanzable hacia 192.168.1.20".to_owned()),
        ),
    ]
}

pub(crate) fn stats(red: u64, path: &str, rtt_ms: f64) -> crate::ui::screens::guest::Stats {
    let ledger = LatencyLedger::new();
    ledger.set_video("AV1 1920×1080 a 60 fps (Vulkan Video)");
    let start = Instant::now();
    let steps = [7_300u64, 150, 250, red, 60, 2_600, 6_000];
    for frame in 1..=120u64 {
        let jitter = (frame * 37) % 900;
        let mut at = start + Duration::from_micros(frame * 16_667);
        ledger.mark(frame, Stage::Captured, at);
        for (stage, step) in Stage::ALL[1..].iter().zip(steps) {
            let extra = if *stage == Stage::Received { jitter } else { 0 };
            at += Duration::from_micros(step + extra);
            ledger.mark(frame, *stage, at);
        }
        ledger.record_encoded_bytes_at(42_000, at);
    }
    let mut stats = crate::ui::screens::guest::shots::sample_stats();
    let link = stats.summary.link.take();
    let input = stats.summary.input.take();
    stats.summary = ledger.summary();
    stats.summary.fps = 60.0;
    stats.summary.bitrate_kbps = 18_400.0;
    stats.summary.fps_recent = 60.0;
    stats.summary.bitrate_recent_kbps = 18_400.0;
    stats.summary.input = input;
    stats.summary.link = link.map(|link| LinkSummary {
        path: path.to_owned(),
        remote: None,
        rtt_ms,
        target_kbps: 20_000,
        loss_percent: 0.8,
        ..link
    });
    stats
}

fn guest_event(app: &mut App, event: SessionEvent) {
    app.update(Message::Event(Event::Guest(event)));
}

fn open_settled(app: &mut App) {
    app.update(Message::Diagnostics(Msg::Open));
    app.overlay_since = app.now.checked_sub(Duration::from_secs(1));
    app.toasts.clear();
}

fn back_in_time(app: &mut App, secs: u64) {
    if let Some(at) = app.now.checked_sub(Duration::from_secs(secs)) {
        app.diagnostics.guest.route.tried_at = Some(at);
    }
}

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("24-diagnostics-relay", guest_relay),
    ("24-diagnostics-direct", guest_direct),
    ("24-diagnostics-lobby", lobby),
    ("24-diagnostics-host", host),
];
