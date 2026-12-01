use super::*;

#[test]
fn capture_times_come_from_the_device_not_the_arrival() {
    let shared = Shared::new(AudioFormat::VOICE);
    let device = Instant::now() - Duration::from_millis(50);
    shared.push(
        AudioFormat::VOICE,
        std::iter::repeat_n(1, 240),
        Some(device),
    );
    shared.push(
        AudioFormat::VOICE,
        std::iter::repeat_n(2, 240),
        Some(device + Duration::from_millis(5)),
    );
    let mut out = Vec::new();
    let frame = shared
        .read_frame(AudioFormat::VOICE, &mut out)
        .expect("frame");
    assert_eq!(
        frame.captured_at, device,
        "the device stamp, not the arrival"
    );
    let before = Instant::now();
    shared.push(AudioFormat::VOICE, std::iter::repeat_n(3, 480), None);
    let frame = shared
        .read_frame(AudioFormat::VOICE, &mut out)
        .expect("frame");
    assert!(frame.captured_at + Duration::from_millis(10) >= before);
    assert!(frame.captured_at + Duration::from_millis(10) <= Instant::now());
}

#[test]
fn taking_without_waiting_leaves_at_most_one_frame_behind() {
    let format = AudioFormat::VOICE;
    let shared = Shared::new(format);
    let start = Instant::now() - Duration::from_millis(100);
    for frame in 0..5u32 {
        shared.push(
            format,
            std::iter::repeat_n(frame as i16, 480),
            Some(start + FRAME * frame),
        );
    }
    let mut out = Vec::new();
    let captured = shared.try_take(format, &mut out).expect("frame");
    assert_eq!(out[0], 3);
    assert_eq!(captured, start + FRAME * 3, "with its real capture time");
    assert_eq!(shared.lock().samples.len(), 480);
    assert_eq!(shared.counters().overruns, 1);
    assert!(shared.try_take(format, &mut out).is_some());
    assert!(
        shared.try_take(format, &mut out).is_none(),
        "with nothing, it does not wait"
    );
    shared.push(format, std::iter::repeat_n(7, 960), Some(start));
    shared.push(format, std::iter::repeat_n(8, 960), Some(start + FRAME * 2));
    assert!(shared.try_take(format, &mut out).is_some());
    assert_eq!(out[0], 7);
    assert_eq!(shared.lock().samples.len(), 960);
}

const FRAME: Duration = crate::FRAME_DURATION;

#[test]
fn on_demand_playback_splits_frames_across_small_quanta() {
    let calls: Arc<Mutex<Vec<Instant>>> = Arc::default();
    let seen = Arc::clone(&calls);
    let mut next = 0i16;
    let mut pull = Pull::new(Box::new(move |out: &mut [i16], played_at: Instant| {
        seen.lock().unwrap().push(played_at);
        for sample in out.as_chunks_mut::<2>().0 {
            sample.fill(next);
            next = next.wrapping_add(1);
        }
    }));
    let delay = Duration::from_millis(10);
    let before = Instant::now();
    let mut heard = Vec::new();
    for _ in 0..15 {
        let mut quantum = [0i16; 256 * 2];
        pull.fill(&mut quantum, 2, delay);
        heard.extend(quantum.as_chunks::<2>().0.iter().map(|s| s[0]));
    }
    let expected: Vec<i16> = (0..15 * 256).map(|i| i as i16).collect();
    assert_eq!(heard, expected);
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 8);
    let first = calls[0];
    assert!(first >= before + delay, "{calls:?}");
    assert!(calls[1] > first, "{calls:?}");
}

#[test]
fn pulling_odd_quanta_asks_for_whole_frames_in_order() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&calls);
    let mut next = 0i16;
    let mut pull = Pull::new(Box::new(move |frame: &mut [i16], at: Instant| {
        frame.fill(next);
        next += 1;
        seen.lock().expect("list").push(at);
    }));
    let mut out = [0i16; 512];
    pull.fill(&mut out, 1, Duration::from_millis(5));
    assert_eq!((out[479], out[480], out[511]), (0, 1, 1));
    pull.fill(&mut out[..448], 1, Duration::ZERO);
    assert_eq!((out[0], out[447]), (1, 1), "it goes on with what was left");
    pull.fill(&mut out[..1], 1, Duration::ZERO);
    assert_eq!(out[0], 2);
    let calls = calls.lock().expect("list");
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[1] - calls[0], Duration::from_millis(10));
}
