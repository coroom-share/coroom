use std::time::{Duration, Instant};

use coroom_session::latency::{
    AudioCounters, AudioSide, AudioStage, AudioTimeline, AudioTrack, InputLatency, LatencyLedger,
    LinkSummary, Stage,
};

use crate::latency::{mark_full, us};

#[test]
fn cpu_copies_are_averaged_per_stage() {
    let ledger = LatencyLedger::new();
    assert!(ledger.summary().cpu_copies.is_empty());
    for _ in 0..4 {
        ledger.record_cpu_copies(Stage::Captured, 0);
        ledger.record_cpu_copies(Stage::Encoded, 1);
        ledger.record_cpu_copies(Stage::Decoded, 2);
    }
    ledger.record_cpu_copies(Stage::Presented, 0);
    let summary = ledger.summary();
    let stages: Vec<Stage> = summary.cpu_copies.iter().map(|c| c.stage).collect();
    assert_eq!(
        stages,
        vec![
            Stage::Captured,
            Stage::Encoded,
            Stage::Decoded,
            Stage::Presented
        ]
    );
    assert_eq!(summary.cpu_copies[2].total, 8);
    assert!((summary.cpu_copies[2].per_frame - 2.0).abs() < 1e-9);
    assert!((summary.cpu_copies_per_frame - 3.0).abs() < 1e-9);
    let table = summary.to_string();
    assert!(
        table.contains("CPU copies per frame: 3.0 (capture 0.0, encoded 1.0"),
        "{table}"
    );
    let json = serde_json::to_value(&summary).unwrap();
    assert_eq!(json["cpu_copies"][1]["stage"], "Encoded");
    assert_eq!(json["cpu_copies_per_frame"], 3.0);
}

#[test]
fn video_pairs_come_in_order_once() {
    let ledger = LatencyLedger::new();
    let base = Instant::now();
    for id in 0..5 {
        ledger.mark(id, Stage::Captured, base + us(id * 1_000));
        if id != 3 {
            ledger.mark(id, Stage::Presented, base + us(id * 1_000 + 50));
        }
    }
    let mut next = 0;
    let mut seen = Vec::new();
    ledger.video_pairs_since(&mut next, |captured, presented| {
        seen.push(presented - captured);
    });
    assert_eq!(seen.len(), 3, "stops at 3, not presented yet");
    assert_eq!(next, 3);
    ledger.mark(3, Stage::Presented, base + us(3_050));
    ledger.video_pairs_since(&mut next, |_, _| seen.push(Duration::ZERO));
    assert_eq!((seen.len(), next), (5, 5));
    ledger.mark(5, Stage::Captured, base);
    for id in 6..40 {
        ledger.mark(id, Stage::Captured, base);
        ledger.mark(id, Stage::Presented, base);
    }
    ledger.video_pairs_since(&mut next, |_, _| seen.push(Duration::ZERO));
    assert_eq!(next, 40);
    assert_eq!(seen.len(), 5 + 34);
}

#[test]
fn audio_timelines_summarise_per_track() {
    let ledger = LatencyLedger::new();
    assert!(ledger.audio_summary().is_none());
    let base = Instant::now();
    for i in 0..100u64 {
        let start = base + Duration::from_millis(i * 10);
        let mut sent = AudioTimeline::default();
        sent.mark(AudioStage::Captured, start);
        sent.mark(AudioStage::Encoded, start + us(500));
        sent.mark(AudioStage::Sent, start + us(700));
        ledger.record_audio(AudioTrack::Voice, AudioSide::Sender, sent);
        let mut heard = AudioTimeline::default();
        heard.mark(AudioStage::Captured, start);
        heard.mark(AudioStage::Received, start + us(2_000));
        heard.mark(AudioStage::Decoded, start + us(22_000));
        heard.mark(AudioStage::Played, start + us(32_000 + i));
        ledger.record_audio(AudioTrack::Voice, AudioSide::Receiver, heard);
    }
    ledger.record_audio_sent(AudioTrack::Voice, 100);
    ledger.set_audio_counters(
        AudioTrack::Voice,
        AudioCounters {
            played: 98,
            concealed: 2,
            recovered_fec: 1,
            ..AudioCounters::default()
        },
    );
    ledger.set_voice_status(vec!["host".into()], "microphone on".into());
    let audio = ledger.summary().audio.expect("audio");
    let voice = audio.track(AudioTrack::Voice).expect("voice");
    assert_eq!(voice.total.samples, 100);
    assert!((32_000..=32_100).contains(&voice.total.p95_us), "{voice:?}");
    assert_eq!(voice.counters.sent, 100);
    assert!((voice.counters.loss_percent() - 2.0).abs() < 1e-9);
    let froms: Vec<AudioStage> = voice.spans.iter().map(|s| s.from).collect();
    assert!(froms.contains(&AudioStage::Captured) && froms.contains(&AudioStage::Decoded));
    assert!(audio.track(AudioTrack::Game).is_none());
    let text = audio.to_string();
    assert!(text.contains("Voice (mouth-to-ear): p50 32.0 ms"), "{text}");
    assert!(text.contains("speaking: host"), "{text}");
    assert!(text.contains("received → decoded"), "{text}");
    let json = serde_json::to_value(&audio).expect("json");
    assert_eq!(json["tracks"][0]["track"], "Voice");
}

#[test]
fn summary_serializes_and_prints_in_english() {
    let ledger = LatencyLedger::new();
    mark_full(&ledger, 1, Instant::now(), 1_500);
    let summary = ledger.summary();
    let json = serde_json::to_value(&summary).unwrap();
    assert_eq!(json["spans"][0]["from"], "Captured");
    assert_eq!(json["total"]["p50_us"], 10_500);
    assert!(
        json.get("link").is_none(),
        "without a remote link it is not serialized"
    );
    let table = summary.to_string();
    assert!(table.contains("capture → encoded"), "{table}");
    assert!(table.contains("Total (capture → presented)"), "{table}");
    assert!(table.contains("10.50"), "{table}");
    assert!(table.contains("encoded → encrypted"), "{table}");

    let mut remote = summary.clone();
    remote.link = Some(LinkSummary {
        path: "relay".to_owned(),
        remote: Some("198.51.100.7:4433".to_owned()),
        rtt_ms: 12.5,
        target_kbps: 8_000,
        loss_percent: 2.0,
        groups_dropped: 1,
        groups_recovered: 9,
        epoch: 3,
        safety_number: "12345 67890".to_owned(),
        peer_fingerprint: "ab".repeat(32),
        peer_name: "Ana".to_owned(),
        sframe: true,
    });
    let table = remote.to_string();
    assert!(
        table.contains("Link with Ana: relay (198.51.100.7:4433) · RTT 12.5 ms"),
        "{table}"
    );
    assert!(table.contains("MLS epoch 3"), "{table}");
    let json = serde_json::to_value(&remote).unwrap();
    assert_eq!(json["link"]["target_kbps"], 8_000);
    assert!(table.contains("Drops"), "{table}");
}

#[test]
fn the_host_input_report_wins_over_local_samples() {
    let ledger = LatencyLedger::new();
    assert_eq!(ledger.summary().input, None);
    ledger.record_input_latency(900, 100, 700, 100);
    ledger.set_input_counts(1, 0);
    let local = ledger.summary().input.expect("local samples");
    assert_eq!((local.samples, local.applied), (1, 1));
    let report = InputLatency {
        samples: 8,
        p50_us: 1_500,
        ..InputLatency::default()
    };
    ledger.set_input_report(report);
    assert_eq!(ledger.summary().input, Some(report));
}
