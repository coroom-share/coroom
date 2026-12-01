use super::*;

pub(crate) fn sample_stats() -> Stats {
    let ledger = LatencyLedger::new();
    ledger.set_video("AV1 1920×1080 a 60 fps (Vulkan Video)");
    let start = Instant::now();
    let steps = [2_600u64, 180, 40, 6_900, 60, 1_700, 3_100];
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
    let mut summary = ledger.summary();
    summary.fps = 60.0;
    summary.bitrate_kbps = 18_400.0;
    summary.fps_recent = 60.0;
    summary.bitrate_recent_kbps = 18_400.0;
    summary.total.p50_us = 48_000;
    summary.link = Some(LinkSummary {
        path: "direct".to_owned(),
        remote: Some("192.0.2.10:4433".to_owned()),
        rtt_ms: 13.8,
        target_kbps: 20_000,
        loss_percent: 0.1,
        groups_dropped: 2,
        groups_recovered: 41,
        epoch: 1,
        safety_number: safety().to_string(),
        peer_fingerprint: "b7".repeat(32),
        peer_name: "Bea".to_owned(),
        sframe: true,
    });
    summary.input = Some(InputLatency {
        samples: 840,
        p50_us: 9_200,
        p95_us: 14_100,
        p99_us: 18_000,
        max_us: 22_500,
        applied: 840,
        dropped: 0,
        queue_p50_us: 300,
        network_p50_us: 8_100,
        inject_p50_us: 800,
        repaired: 2,
    });
    Stats {
        summary,
        allowed: coroom_session::input::capture::Allowed {
            keyboard_mouse: true,
            gamepad_slot: None,
        },
        mic_muted: false,
        game_muted: false,
        voice: true,
        speaking: false,
        audio_status: "micrófono activo".to_owned(),
        window_copies: 0,
    }
}
