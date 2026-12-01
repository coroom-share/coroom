use super::*;

#[test]
fn the_mix_paces_itself_and_skips_excluded_apps() {
    let fake = Arc::new(Fake::default());
    let mut source = AppMixSource::new(
        Arc::clone(&fake) as Arc<dyn AppBackend>,
        AppFilter::AllExcept(vec!["voice".into()]),
    );
    source.start(&AudioConfig::game()).expect("start");
    assert_eq!(
        source.taps.lock().unwrap().len(),
        1,
        "the voice is not opened"
    );
    let loud = fake.stream("a");
    let device = Instant::now() - Duration::from_millis(30);
    loud.push(
        AudioFormat::GAME,
        std::iter::repeat_n(1000, AudioFormat::GAME.samples_per_frame()),
        Some(device),
    );
    let mut frame = Vec::new();
    let started = Instant::now();
    let first = source.read(&mut frame).expect("frame");
    assert_eq!(first.samples, AudioFormat::GAME.samples_per_frame());
    assert_eq!(first.captured_at, device, "the real capture time");
    assert!(frame.iter().all(|&s| s > 0), "the game plays");
    source.read(&mut frame).expect("frame");
    source.read(&mut frame).expect("frame");
    assert!(frame.iter().all(|&s| s == 0));
    let elapsed = started.elapsed();
    assert!(
        elapsed >= FRAME_DURATION * 2 - Duration::from_millis(2),
        "{elapsed:?}"
    );
    assert!(source.describe().contains("except voice"));
    source.stop();
    assert_eq!(source.read(&mut frame), Err(AudioError::Stopped));
}

#[test]
fn the_mix_follows_the_capture_clock_instead_of_inserting_silence() {
    let fake = Arc::new(Fake::default());
    let mut source = AppMixSource::new(
        Arc::clone(&fake) as Arc<dyn AppBackend>,
        AppFilter::Only(vec!["game".into()]),
    );
    source.start(&AudioConfig::game()).expect("start");
    let loud = fake.stream("a");
    let frame_of = |value: i16| std::iter::repeat_n(value, AudioFormat::GAME.samples_per_frame());
    loud.push(AudioFormat::GAME, frame_of(i16::MAX), None);
    let mut frame = Vec::new();
    let first_started = Instant::now();
    source.read(&mut frame).expect("frame");
    assert!(frame.iter().all(|&s| s == i16::MAX), "{:?}", &frame[..4]);
    let pusher = {
        let loud = Arc::clone(&loud);
        thread::spawn(move || {
            thread::park_timeout(FRAME_DURATION * 2);
            loud.push(
                AudioFormat::GAME,
                std::iter::repeat_n(-1234, AudioFormat::GAME.samples_per_frame()),
                None,
            );
        })
    };
    source.read(&mut frame).expect("frame");
    let returned = Instant::now();
    pusher.join().expect("thread");
    let silent = frame.iter().all(|&s| s == 0);
    if silent {
        assert!(
            returned.duration_since(first_started) >= SILENCE_AFTER,
            "silence after {:?}: it did not wait for the capture",
            returned.duration_since(first_started)
        );
    } else {
        assert!(frame.iter().all(|&s| s == -1234), "the frame arrives whole");
    }
    coroom_testkit::timing_assert!(
        !silent,
        "the capture took longer than {SILENCE_AFTER:?} to deliver the frame"
    );
}
