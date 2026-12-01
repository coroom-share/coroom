use super::*;

#[test]
fn twenty_millisecond_packets_are_measured_in_frames() {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let (mut seq, mut pending, mut played) = (0u32, false, Vec::new());
    for tick in 0..400u32 {
        let now = base + FRAME_DURATION * tick + 5 * MS;
        loop {
            let at = base + FRAME_DURATION * (2 * seq + 2) + 3 * MS;
            if at > now {
                break;
            }
            buffer.push_frames(seq, seq * 20_000, 0, 2, &packet(seq), at);
            seq += 1;
        }
        if pending {
            pending = false;
            continue;
        }
        match buffer.pop(now) {
            Pop::Frame(frame) => {
                assert_eq!(frame.frames, 2);
                pending = true;
                played.push(frame.seq);
            }
            Pop::Plc(lost) => pending = lost.frames == 2,
            Pop::Wait => {}
        }
    }
    let stats = buffer.stats();
    assert_eq!((stats.trimmed, stats.stretched), (0, 0), "{stats:?}");
    assert_eq!(stats.concealed + stats.underruns, 0, "{stats:?}");
    assert!(played.windows(2).all(|w| w[1] == w[0] + 1), "{played:?}");
    assert!(played.len() >= 190, "{}", played.len());
    assert!((stats.target_ms - 20.0).abs() < 1e-6, "{stats:?}");
    assert!(
        stats.level_frames >= 2.0,
        "a packet is two frames: {stats:?}"
    );
    assert!((stats.lead_ms - 12.0).abs() < 0.5, "{stats:?}");
    let mut buffer = JitterBuffer::new();
    for seq in [0u32, 1, 3] {
        buffer.push_frames(seq, seq * 20_000, 0, 2, &packet(seq), base);
    }
    let later = base + Duration::from_secs(1);
    assert!(matches!(
        buffer.pop(later),
        Pop::Frame(FrameRef {
            seq: 0,
            frames: 2,
            ..
        })
    ));
    assert!(matches!(
        buffer.pop(later),
        Pop::Frame(FrameRef { seq: 1, .. })
    ));
    match buffer.pop(later) {
        Pop::Plc(lost) => assert_eq!((lost.seq, lost.frames, lost.stretch), (2, 2, false)),
        other => panic!("{other:?}"),
    }
    assert_eq!(buffer.stats().max_gap_frames, 2);
}

#[test]
fn arrivals_around_the_tick_keep_the_frame_they_need() {
    let wobble =
        |seq: u32| Duration::from_micros(u64::from(seq.wrapping_mul(2_654_435_761) >> 22) % 2000);
    let (wait, stats) = hold(4 * MS, wobble, -10);
    assert_eq!((stats.trimmed, stats.stretched), (0, 0), "{stats:?}");
    assert_eq!(stats.concealed + stats.underruns, 0, "{stats:?}");
    assert!(wait < 16.0 && wait > 14.0, "{wait} ms");
}

#[test]
fn slow_clock_drift_costs_one_adjustment_per_frame_of_drift() {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let mut seq = 0u32;
    for tick in 0..3_000u32 {
        let now = base + FRAME_DURATION * tick + 5 * MS;
        loop {
            let drift = Duration::from_micros(u64::from(seq) * 10);
            let at = base + FRAME_DURATION * seq + 3 * MS - drift.min(3 * MS - MS);
            if at > now {
                break;
            }
            buffer.push(seq, seq * 10_000, 0, &packet(seq), at);
            seq += 1;
        }
        let _ = buffer.pop(now);
    }
    let stats = buffer.stats();
    println!("{stats:?}");
    assert_eq!(stats.concealed + stats.underruns, 0, "{stats:?}");
    assert_eq!(stats.stretched, 0, "{stats:?}");
    assert!(stats.trimmed <= 2, "{stats:?}");
}

#[test]
fn arrivals_getting_later_cost_a_few_late_frames_and_one_stretch() {
    let shift = |seq: u32| MS * (1 + u32::from(seq >= 200) * 8 + seq * 7 % 9);
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let mut seq = 0u32;
    let mut settled = None;
    for tick in 0..400u32 {
        let now = base + FRAME_DURATION * tick + 5 * MS;
        loop {
            let at = base + FRAME_DURATION * seq + shift(seq);
            if at > now {
                break;
            }
            buffer.push(seq, seq * 10_000, 0, &packet(seq), at);
            seq += 1;
        }
        let _ = buffer.pop(now);
        if tick == 230 {
            settled = Some(buffer.stats());
        }
    }
    let stats = buffer.stats();
    println!("{stats:?}");
    assert_eq!(stats.underruns, 0, "{stats:?}");
    assert!(stats.late <= 3, "{stats:?}");
    assert!(stats.concealed <= 3, "{stats:?}");
    assert_eq!(stats.stretched, 1, "{stats:?}");
    let settled = settled.expect("snapshot at frame 230");
    assert!((settled.jitter_p99_ms - 16.0).abs() < 1e-6, "{settled:?}");
    assert!(stats.jitter_p99_ms <= 9.0, "{stats:?}");
    assert_eq!(
        (stats.late, stats.concealed),
        (settled.late, settled.concealed),
        "{settled:?}"
    );
}
