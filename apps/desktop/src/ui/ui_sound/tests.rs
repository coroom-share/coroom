use super::*;

fn shared(gain: f32, muted: bool) -> (Shared, Receiver<Request>) {
    let (sender, receiver) = mpsc::channel();
    let shared = Shared {
        gain: AtomicU32::new(gain.to_bits()),
        muted: AtomicBool::new(muted),
        device: Mutex::new(None),
        last_hover: Mutex::new(None),
        cache: Mutex::new(HashMap::new()),
        queue: Mutex::new(sender),
    };
    (shared, receiver)
}

#[test]
fn nothing_sounds_when_off_or_muted() {
    let (off, queue) = shared(0.0, false);
    play(&off, Cue::Press);
    assert!(queue.try_recv().is_err(), "off");
    let (muted, queue) = shared(1.0, true);
    play(&muted, Cue::Confirm);
    assert!(queue.try_recv().is_err(), "with the input taken");
    let (on, queue) = shared(0.25, false);
    play(&on, Cue::Press);
    let request = queue.try_recv().expect("plays");
    let full = tones::cue_samples(Cue::Press);
    assert_eq!(request.samples.len(), full.len());
    assert!((request.samples[full.len() / 3] - full[full.len() / 3] * 0.25).abs() < 1e-6);
}

#[test]
fn hovering_sounds_at_most_once_per_gap() {
    let (on, queue) = shared(1.0, false);
    play(&on, Cue::Hover { x: 0.2 });
    play(&on, Cue::Hover { x: 0.8 });
    assert_eq!(
        queue.try_iter().count(),
        1,
        "the second one, within {HOVER_GAP:?}"
    );
    play(&on, Cue::Press);
    assert_eq!(queue.try_iter().count(), 1);
}

#[test]
fn overlapping_sounds_mix_from_the_start() {
    let mut pending = vec![0.25, 0.25];
    mix(&mut pending, &[0.5, 0.5, 0.5]);
    assert_eq!(pending, vec![0.75, 0.75, 0.5]);
}

#[test]
fn every_cue_is_short_quiet_and_silent_at_the_edges() {
    let cues = [
        Cue::Hover { x: 0.0 },
        Cue::Hover { x: 1.0 },
        Cue::Press,
        Cue::Confirm,
        Cue::Toggle(true),
        Cue::Toggle(false),
        Cue::Open,
        Cue::Close,
        Cue::Navigate,
        Cue::Copied,
        Cue::Error,
    ];
    for cue in cues {
        let samples = tones::cue_samples(cue);
        let seconds = samples.len() as f64 / f64::from(tones::RATE);
        assert!(seconds > 0.0 && seconds <= 0.2, "{cue:?} lasts {seconds} s");
        let peak = samples.iter().fold(0f32, |peak, s| peak.max(s.abs()));
        assert!(
            peak > 0.0 && peak < tones::PEAK as f32,
            "{cue:?}: peak {peak}"
        );
        assert_eq!(
            samples.first().copied(),
            Some(0.0),
            "{cue:?} starts at zero"
        );
        assert_eq!(samples.last().copied(), Some(0.0), "{cue:?} ends at zero");
    }
    let loudness = |cue| {
        let samples: Vec<f64> = tones::cue_samples(cue)
            .iter()
            .map(|s| f64::from(*s))
            .collect();
        tones::max_momentary_loudness(&samples)
    };
    assert!(loudness(Cue::Hover { x: 0.5 }) < loudness(Cue::Press));
    assert_ne!(
        tones::cue_samples(Cue::Hover { x: 0.0 }),
        tones::cue_samples(Cue::Hover { x: 1.0 })
    );
}

#[test]
fn configuring_reaches_the_installed_player() {
    install();
    install();
    let shared = SHARED.get().expect("installed");
    configure(-1.0, Some("speakers"));
    assert_eq!(f32::from_bits(shared.gain.load(Ordering::Relaxed)), -1.0);
    assert_eq!(
        shared.device.lock().expect("device").as_deref(),
        Some("speakers")
    );
    configure(0.0, None);
    assert_eq!(f32::from_bits(shared.gain.load(Ordering::Relaxed)), 0.0);
    assert_eq!(shared.device.lock().expect("device").as_deref(), None);
}
