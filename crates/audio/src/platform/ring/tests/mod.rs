use super::*;

mod take;

#[test]
fn a_device_gap_keeps_the_capture_times_in_line() {
    let format = AudioFormat::VOICE;
    let shared = Shared::new(format);
    let t0 = Instant::now();
    shared.push(format, std::iter::repeat_n(5, 480), Some(t0));
    shared.push_gap(format, 480);
    shared.push(
        format,
        std::iter::repeat_n(9, 480),
        Some(t0 + Duration::from_millis(20)),
    );
    let mut out = Vec::new();
    let first = shared.read_frame(format, &mut out).expect("frame");
    assert_eq!(
        first.captured_at, t0,
        "what came before the gap keeps its time"
    );
    assert!(out.iter().all(|s| *s == 5));
    let gap = shared.read_frame(format, &mut out).expect("gap");
    assert_eq!(gap.captured_at, t0 + Duration::from_millis(10));
    assert!(out.iter().all(|s| *s == 0), "the gap is silence");
    let after = shared.read_frame(format, &mut out).expect("frame");
    assert_eq!(after.captured_at, t0 + Duration::from_millis(20));
    assert!(out.iter().all(|s| *s == 9));
    shared.push_gap(format, u64::MAX);
    let ring = shared.lock();
    assert_eq!(ring.samples.len(), ring.capacity);
}

#[test]
fn arrivals_wake_whoever_waits_for_any_capture() {
    let format = AudioFormat::GAME;
    let arrivals = Arc::new(Arrivals::default());
    let shared = Shared::new(format);
    shared.notify_arrivals_to(Arc::clone(&arrivals));
    let seen = arrivals.generation();
    assert!(!shared.has_frame(format));
    let pusher = {
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            shared.push(
                format,
                std::iter::repeat_n(1, format.samples_per_frame()),
                None,
            );
        })
    };
    arrivals.wait(seen, Instant::now() + Duration::from_secs(10));
    pusher.join().expect("thread");
    assert_ne!(arrivals.generation(), seen);
    assert!(shared.has_frame(format));
    let seen = arrivals.generation();
    let deadline = Instant::now() + Duration::from_millis(5);
    arrivals.wait(seen, deadline);
    assert!(Instant::now() >= deadline);
}

#[test]
fn frames_flow_through_the_ring() {
    let shared = Shared::new(AudioFormat::VOICE);
    shared.push(AudioFormat::VOICE, (0..1000).map(|i| i as i16), None);
    let mut out = Vec::new();
    let captured = shared
        .read_frame(AudioFormat::VOICE, &mut out)
        .expect("frame");
    assert_eq!(captured.samples, 480);
    assert_eq!(out[0], 0);
    assert_eq!(out[479], 479);
    let mut device = [0i16; 600];
    shared.pop_into(&mut device);
    assert_eq!((device[0], device[519], device[520]), (480, 999, 0));
    let before = Instant::now();
    let played = shared
        .write_frame(AudioFormat::VOICE, &[7; 480], Duration::from_millis(10))
        .expect("queue");
    assert!(played.played_at_estimate >= before + Duration::from_millis(10));
    coroom_testkit::timing_assert!(
        played.played_at_estimate > Instant::now(),
        "the estimated time had passed when the write returned: the thread stalled for more than 10 ms"
    );
    shared.pop_into(&mut device[..480]);
    assert!(device[..480].iter().all(|s| *s == 7));
    let silent = shared
        .read_frame(AudioFormat::VOICE, &mut out)
        .expect("silence");
    assert_eq!(silent.samples, 480);
    assert!(out.iter().all(|s| *s == 0));
    shared.fail(AudioError::DeviceLost);
    assert_eq!(
        shared.read_frame(AudioFormat::VOICE, &mut out),
        Err(AudioError::DeviceLost)
    );
    assert_eq!(
        shared.counters(),
        DeviceCounters {
            underruns: 2,
            overruns: 0
        }
    );
    assert_eq!(shared.failure(), Some(AudioError::DeviceLost));
}

#[test]
fn overruns_and_underruns_are_counted() {
    let shared = Shared::new(AudioFormat::VOICE);
    shared.push(
        AudioFormat::VOICE,
        std::iter::repeat_n(1, 24_000 + 10),
        None,
    );
    assert_eq!(shared.counters().overruns, 10);
    shared.note_underrun();
    assert_eq!(shared.counters().underruns, 1);
}
