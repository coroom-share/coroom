use std::time::Duration;

use super::{Counters, LinkCounters, StatsWindow, bump};
use crate::latency::{AudioCounters, AudioTrack, LatencyLedger, Stage};

#[test]
fn lines_report_rates_since_the_previous_one() {
    let counters = Counters::default();
    let ledger = LatencyLedger::new();
    let mut window = StatsWindow::new(&counters, &ledger);
    for _ in 0..30 {
        bump(&counters.encoded);
    }
    counters.record_encode(Duration::from_millis(2));
    counters.record_encode(Duration::from_millis(4));
    ledger.record_drop(Stage::Sent);
    bump(&counters.forced_keyframes);
    let line = window.host_line(&counters, &ledger, 8_000);
    assert!(line.contains("forced intra 1"), "{line}");
    assert!(line.contains("drops send=1"), "{line}");
    assert!(line.contains("target 8000 kbit/s"), "{line}");
    assert!(line.contains("(source gives "), "{line}");
    let line = window.host_line(&counters, &ledger, 8_000);
    assert!(line.contains("forced intra 0"), "{line}");
    assert!(line.contains("drops 0"), "{line}");
    let line = window.guest_line(
        &counters,
        &ledger,
        LinkCounters {
            dropped: 2,
            ..LinkCounters::default()
        },
    );
    assert!(line.contains("groups lost 2"), "{line}");
}

#[test]
fn the_audio_line_counts_what_is_new_per_track() {
    let counters = Counters::default();
    let ledger = LatencyLedger::new();
    let mut window = StatsWindow::new(&counters, &ledger);
    assert_eq!(window.audio_line(&ledger), None, "no audio, no line");
    let game = |received, concealed, device_underruns| AudioCounters {
        received,
        concealed,
        device_underruns,
        max_gap_frames: 3,
        jitter_target_ms: 20.0,
        ..AudioCounters::default()
    };
    ledger.set_audio_counters(AudioTrack::Game, game(250, 4, 2));
    let line = window.audio_line(&ledger).unwrap();
    assert!(
        line.contains("game audio: receives 250, concealed 4"),
        "{line}"
    );
    assert!(line.contains("output starved 2"), "{line}");
    assert!(line.contains("played from copies 0"), "{line}");
    assert!(!line.contains("voice"), "{line}");
    ledger.set_audio_counters(AudioTrack::Game, game(500, 5, 2));
    let line = window.audio_line(&ledger).unwrap();
    assert!(line.contains("receives 250, concealed 1"), "{line}");
    assert!(line.contains("output starved 0"), "{line}");
    ledger.set_audio_counters(AudioTrack::Game, game(10, 0, 0));
    let line = window.audio_line(&ledger).unwrap();
    assert!(line.contains("receives 10,"), "{line}");
}
