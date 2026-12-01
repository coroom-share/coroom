use super::*;

#[test]
fn steady_arrivals_play_every_frame_after_the_target() {
    let (out, stats) = run(200, |_| Some(2 * MS));
    let first = out
        .iter()
        .position(|s| s.starts_with('F'))
        .expect("something plays");
    assert!((2..=4).contains(&first), "{first}: {out:?}");
    assert_eq!((stats.trimmed, stats.stretched), (1, 0), "{stats:?}");
    assert_eq!(stats.played + stats.trimmed, 200, "{out:?}");
    assert_eq!(stats.concealed, 0);
    assert_eq!(stats.max_gap_frames, 0, "{out:?}");
    assert!((stats.target_ms - 10.0).abs() < 1e-6, "{stats:?}");
    assert_eq!(stats.jitter_p99_ms, 0.0, "{stats:?}");
}

#[test]
fn reordering_and_losses_are_concealed_without_long_gaps() {
    let lost = |seq: u32| seq % 33 == 5;
    let (out, stats) = run(590, |seq| {
        if lost(seq) {
            None
        } else {
            Some(MS * (2 + (seq * 7919 % 16)))
        }
    });
    println!("{stats:?}");
    let expected_lost = (0..590).filter(|seq| lost(*seq)).count() as u64;
    assert!(stats.concealed >= expected_lost, "{stats:?}");
    assert!(stats.max_gap_frames <= 1, "{stats:?}\n{out:?}");
    assert_eq!(stats.late, 0, "the target covers the reordering: {stats:?}");
    assert!((stats.jitter_p99_ms - 15.0).abs() < 1e-6, "{stats:?}");
    assert!(
        stats.target_ms >= 25.0 && stats.target_ms <= 60.0,
        "{stats:?}"
    );
    let played: Vec<u32> = out
        .iter()
        .filter_map(|s| s.strip_prefix('F').and_then(|n| n.parse().ok()))
        .collect();
    assert!(played.windows(2).all(|w| w[1] > w[0]), "{played:?}");
}

#[test]
fn the_target_grows_with_jitter_and_stays_bounded() {
    let (_, calm) = run(400, |_| Some(MS));
    let (_, jittery) = run(400, |seq| Some(MS * (seq * 31 % 40)));
    let (_, wild) = run(400, |seq| Some(MS * (seq * 31 % 150)));
    println!("calm {calm:?}\njitter {jittery:?}\nwild {wild:?}");
    assert!(jittery.target_ms > calm.target_ms);
    assert!((calm.target_ms - 10.0).abs() < 1e-6, "{calm:?}");
    assert!(wild.target_ms <= 60.0);
    assert!(jittery.jitter_p95_ms > 30.0);
    assert!(jittery.jitter_p99_ms >= jittery.jitter_p95_ms);
}

#[test]
fn a_few_late_packets_raise_the_margin_within_the_burst() {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let late = |seq: u32| matches!(seq, 150 | 152 | 154);
    let mut raised_at = None;
    let mut lowered_at = None;
    for tick in 0..500u32 {
        let now = base + FRAME_DURATION * tick + 5 * MS;
        for seq in 0..tick + 3 {
            let at = base + FRAME_DURATION * seq + if late(seq) { 28 * MS } else { 3 * MS };
            if at <= now && at > now - FRAME_DURATION {
                buffer.push(seq, seq * 10_000, 0, &packet(seq), at);
            }
        }
        let _ = buffer.pop(now);
        let stats = buffer.stats();
        if raised_at.is_none() && stats.jitter_p99_ms > 20.0 {
            raised_at = Some(tick);
        }
        if let Some(raised) = raised_at
            && lowered_at.is_none()
            && tick > raised
            && stats.jitter_p99_ms < 1.0
        {
            lowered_at = Some(tick);
        }
    }
    let stats = buffer.stats();
    println!("{stats:?}, rises at {raised_at:?}, falls at {lowered_at:?}");
    assert!(
        raised_at.is_some_and(|tick| (155..=157).contains(&tick)),
        "{raised_at:?}"
    );
    assert!(
        lowered_at.is_some_and(|tick| (350..=360).contains(&tick)),
        "{lowered_at:?}"
    );
    assert!(stats.late >= 1, "{stats:?}");
    assert!(stats.concealed + stats.underruns >= 1, "{stats:?}");
    assert!(stats.max_gap_frames <= 3, "{stats:?}");
}

#[test]
fn late_duplicate_and_far_packets() {
    let mut buffer = JitterBuffer::new();
    let now = Instant::now();
    assert!(buffer.push(10, 0, 0, b"a", now));
    assert!(!buffer.push(10, 0, 0, b"a", now), "repeated");
    assert!(!buffer.push(11, 0, 0, &[], now), "empty");
    assert!(
        !buffer.push(12, 0, 0, &[0; MAX_PACKET + 1], now),
        "too large"
    );
    assert!(matches!(
        buffer.pop(now + 30 * MS),
        Pop::Frame(FrameRef { seq: 10, .. })
    ));
    assert!(!buffer.push(9, 0, 0, b"b", now), "late");
    assert_eq!(buffer.stats().late, 1);
    assert_eq!(buffer.stats().duplicates, 1);
    assert!(buffer.push(10_000, 0, 0, b"c", now));
    assert!(matches!(
        buffer.pop(now + 60 * MS),
        Pop::Frame(FrameRef { seq: 10_000, .. })
    ));
}

#[test]
fn a_silent_sender_is_not_a_loss() {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    for seq in 0..5u32 {
        let flags = if seq == 4 { DTX } else { 0 };
        buffer.push(seq, seq * 10_000, flags, b"v", base + FRAME_DURATION * seq);
    }
    let mut gaps = 0;
    for tick in 0..40u32 {
        if let Pop::Plc(_) = buffer.pop(base + 30 * MS + FRAME_DURATION * tick) {
            gaps += 1;
        }
    }
    assert_eq!(gaps, 0);
    assert_eq!(buffer.stats().max_gap_frames, 0);
    let later = base + Duration::from_secs(1);
    buffer.push(5, 1_000_000, 0, b"w", later);
    assert_eq!(buffer.pop(later), Pop::Wait);
    assert!(matches!(
        buffer.pop(later + 25 * MS),
        Pop::Frame(FrameRef { seq: 5, .. })
    ));
}
