use super::*;

#[test]
fn two_captures_out_of_phase_mix_at_one_frame_per_period() {
    const FRAMES: u32 = 40;
    let fake = Arc::new(Fake::default());
    let mut source = AppMixSource::new(
        Arc::clone(&fake) as Arc<dyn AppBackend>,
        AppFilter::AllExcept(Vec::new()),
    );
    source.start(&AudioConfig::game()).expect("start");
    let started = Instant::now();
    let pushers: Vec<_> = [
        ("a", 1000_i16, Duration::ZERO),
        ("b", 100, FRAME_DURATION / 2),
    ]
    .into_iter()
    .map(|(stream, value, phase)| {
        let shared = fake.stream(stream);
        thread::spawn(move || {
            for frame in 0..FRAMES {
                let at = started + phase + FRAME_DURATION * frame;
                thread::sleep(at.saturating_duration_since(Instant::now()));
                shared.push(
                    AudioFormat::GAME,
                    std::iter::repeat_n(value, AudioFormat::GAME.samples_per_frame()),
                    None,
                );
            }
        })
    })
    .collect();
    let mut frame = Vec::new();
    let (mut audio, mut both) = (0_u32, 0_u32);
    loop {
        source.read(&mut frame).expect("frame");
        let value = frame[0];
        assert!(
            frame.iter().all(|&s| s == value),
            "split frame: {:?}",
            &frame[..4]
        );
        assert!(
            matches!(value, 0 | 100 | 1000 | 1100),
            "mix with foreign values: {value}"
        );
        if value == 0 {
            if pushers.iter().all(|pusher| pusher.is_finished()) {
                break;
            }
            continue;
        }
        audio += 1;
        both += u32::from(value == 1100);
    }
    for pusher in pushers {
        pusher.join().expect("thread");
    }
    assert!(audio > 0, "no audio came out");
    coroom_testkit::timing_assert!(
        audio <= FRAMES + 2 && both + 4 >= FRAMES,
        "{audio} frames with audio ({both} with both applications) of {FRAMES} per application"
    );
}

#[test]
fn the_lead_capture_sets_the_pace() {
    const FRAMES: u32 = 40;
    let format = AudioFormat::GAME;
    let taps: HashMap<String, Tap> = ["a", "b"]
        .into_iter()
        .map(|stream| {
            let tap = Tap {
                shared: Shared::new(format),
                _guard: Box::new(()),
            };
            (stream.to_owned(), tap)
        })
        .collect();
    let push = |stream: &str| {
        taps[stream].shared.push(
            format,
            std::iter::repeat_n(1, format.samples_per_frame()),
            None,
        );
    };
    let mut lead = None;
    let mut scratch = Vec::new();
    let mut mix = |lead: &mut Option<String>, mixes: &mut u32, both: &mut u32| {
        while pace(&taps, lead, format) {
            let taken = taps
                .values()
                .filter(|tap| tap.shared.try_take(format, &mut scratch).is_some())
                .count();
            *mixes += 1;
            *both += u32::from(taken == 2);
        }
    };
    let (mut mixes, mut both) = (0, 0);
    for _ in 0..FRAMES {
        push("a");
        mix(&mut lead, &mut mixes, &mut both);
        push("b");
        mix(&mut lead, &mut mixes, &mut both);
    }
    assert_eq!(lead.as_deref(), Some("a"), "the first one sets the pace");
    assert_eq!(mixes, FRAMES, "one mix per frame, not one per arrival");
    assert_eq!(both, FRAMES - 1, "all with both except the first");
    let (mut mixes, mut both) = (0, 0);
    mix(&mut lead, &mut mixes, &mut both);
    assert_eq!(mixes, 0, "a frame of delay is waited for");
    push("b");
    mix(&mut lead, &mut mixes, &mut both);
    assert_eq!(
        lead.as_deref(),
        Some("b"),
        "with a full queue, the pace moves to the other"
    );
    assert_eq!(mixes, 2, "what was waiting comes out whole");
    assert!(!taps["b"].shared.has_frame(format));
}
