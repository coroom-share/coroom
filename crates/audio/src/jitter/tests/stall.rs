use super::*;

#[test]
fn a_device_stall_is_trimmed_on_the_next_request() {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let mut seq = 0u32;
    let mut waits = Vec::new();
    let mut after_stall = None;
    for tick in 0..400u32 {
        let now = base + FRAME_DURATION * tick + Duration::from_micros(500);
        loop {
            let at = base + FRAME_DURATION * seq + 2 * MS;
            if at > now {
                break;
            }
            buffer.push(seq, seq * 10_000, 0, &packet(seq), at);
            seq += 1;
        }
        if (200..205).contains(&tick) {
            continue;
        }
        match buffer.pop(now) {
            Pop::Frame(frame) => {
                let wait = (now - (base + FRAME_DURATION * frame.seq)).as_secs_f64() * 1000.0;
                waits.push((tick, wait));
            }
            Pop::Wait if waits.is_empty() => {}
            other => panic!("tick {tick}: {other:?}"),
        }
        if tick == 205 {
            after_stall = Some(buffer.stats());
        }
    }
    let stats = buffer.stats();
    println!("{stats:?}");
    let after_stall = after_stall.expect("snapshot after the stall");
    for (tick, wait) in &waits {
        if (150..200).contains(tick) || *tick >= 205 {
            assert!(
                (wait - 10.5).abs() < 0.6,
                "tick {tick}: {wait} ms {stats:?}"
            );
        }
    }
    assert_eq!(after_stall.trimmed, 6, "{after_stall:?}");
    assert_eq!(stats.trimmed, after_stall.trimmed, "{stats:?}");
    assert_eq!(
        (
            stats.concealed,
            stats.stretched,
            stats.late,
            stats.underruns
        ),
        (0, 0, 0, 0),
        "{stats:?}"
    );
}

#[test]
fn one_late_packet_costs_one_plc_and_nothing_else() {
    let (_, steady) = run(300, |_| Some(2 * MS));
    let (out, stats) = run(300, |seq| Some(if seq == 30 { 27 * MS } else { 2 * MS }));
    println!("{stats:?}");
    assert_eq!(stats.late, 1, "{stats:?}");
    assert_eq!(stats.concealed, 1, "{stats:?}");
    assert_eq!(
        out.iter().filter(|s| s.starts_with('L')).count(),
        1,
        "{out:?}"
    );
    assert_eq!(stats.stretched, steady.stretched, "{stats:?}");
    assert_eq!(stats.trimmed, steady.trimmed, "{stats:?}");
    assert_eq!(stats.underruns, 0, "{stats:?}");
    assert_eq!(stats.max_gap_frames, 1, "{stats:?}");
    assert!(
        (stats.target_ms - steady.target_ms).abs() < 1e-6,
        "{stats:?}"
    );
}

#[test]
fn priming_leaves_air_for_requests_off_the_grid() {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let mut seq = 0u32;
    for tick in 0..300u32 {
        let early = if tick % 3 == 2 { 2_500 } else { 0 };
        let now = base + FRAME_DURATION * tick + Duration::from_micros(500)
            - Duration::from_micros(early);
        loop {
            let at = base + FRAME_DURATION * seq + Duration::from_micros(8_600);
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
    assert_eq!(
        (stats.late, stats.concealed, stats.underruns),
        (0, 0, 0),
        "{stats:?}"
    );
    assert!(stats.played >= 290, "{stats:?}");
}
