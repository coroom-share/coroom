use super::*;

#[test]
fn a_rumble_effect_plays_for_its_length_and_stops() {
    let t0 = Instant::now();
    let mut ff = UinputRumble::default();
    assert_eq!(ff.poll(t0), None, "no effects, stopped");
    ff.upload(0, Rumble::new(0x8000, 0x4000), 100, 0);
    assert_eq!(ff.poll(t0), None, "uploaded, it does not play until played");
    ff.play(0, 1, t0);
    assert_eq!(ff.poll(t0), Some(Rumble::new(0x8000, 0x4000)));
    assert_eq!(ff.poll(t0 + 50 * MS), None, "unchanged");
    assert_eq!(ff.poll(t0 + 100 * MS), Some(Rumble::OFF));
    assert!(ff.playing.is_empty());
    ff.play(0, 1, t0 + 200 * MS);
    assert_eq!(ff.poll(t0 + 200 * MS), Some(Rumble::new(0x8000, 0x4000)));
    ff.play(0, 0, t0 + 210 * MS);
    assert_eq!(ff.poll(t0 + 210 * MS), Some(Rumble::OFF));
    assert_eq!(ff.reported(), Rumble::OFF);
}

#[test]
fn an_endless_effect_waits_its_delay_and_plays_until_stopped_or_erased() {
    let t0 = Instant::now();
    let mut ff = UinputRumble::default();
    ff.upload(3, Rumble::new(0xFFFF, 0), 0, 20);
    ff.play(3, 1, t0);
    assert_eq!(ff.poll(t0 + 10 * MS), None, "in its delay, stopped");
    assert_eq!(ff.poll(t0 + 20 * MS), Some(Rumble::new(0xFFFF, 0)));
    assert_eq!(
        ff.poll(t0 + 60_000 * MS),
        None,
        "without length, until stopped"
    );
    ff.upload(3, Rumble::new(0x1000, 0x2000), 0, 20);
    assert_eq!(ff.poll(t0 + 60_001 * MS), Some(Rumble::new(0x1000, 0x2000)));
    ff.erase(3);
    assert_eq!(ff.poll(t0 + 60_002 * MS), Some(Rumble::OFF));
    ff.play(3, 1, t0 + 60_003 * MS);
    assert_eq!(ff.poll(t0 + 60_003 * MS), None);
}

#[test]
fn repeated_effects_pause_in_their_delay_and_end_after_the_count() {
    let t0 = Instant::now();
    let mut ff = UinputRumble::default();
    ff.upload(1, Rumble::new(0x3000, 0x3000), 50, 10);
    ff.play(1, 2, t0);
    let on = Rumble::new(0x3000, 0x3000);
    assert_eq!(ff.current(t0 + 5 * MS), Rumble::OFF);
    assert_eq!(ff.current(t0 + 10 * MS), on);
    assert_eq!(ff.current(t0 + 59 * MS), on);
    assert_eq!(ff.current(t0 + 65 * MS), Rumble::OFF, "second delay");
    assert_eq!(ff.current(t0 + 70 * MS), on, "second time");
    assert_eq!(ff.current(t0 + 119 * MS), on);
    assert_eq!(ff.current(t0 + 120 * MS), Rumble::OFF, "both ended");
    assert!(ff.playing.is_empty());
}

#[test]
fn effects_add_up_saturating_and_follow_the_gain() {
    let t0 = Instant::now();
    let mut ff = UinputRumble::default();
    ff.upload(0, Rumble::new(0xC000, 0x1000), 0, 0);
    ff.upload(1, Rumble::new(0x8000, 0x2000), 0, 0);
    ff.play(0, 1, t0);
    ff.play(1, 1, t0);
    assert_eq!(ff.poll(t0), Some(Rumble::new(0xFFFF, 0x3000)));
    ff.set_gain(0x8000);
    let half = |value: u32| (value * 0x8000 / 0xFFFF) as u16;
    assert_eq!(
        ff.poll(t0),
        Some(Rumble::new(
            half(0xC000) + half(0x8000),
            half(0x1000) + half(0x2000)
        ))
    );
    ff.set_gain(-5);
    assert_eq!(
        ff.poll(t0),
        Some(Rumble::OFF),
        "zero gain (and out of range)"
    );
    ff.set_gain(i32::MAX);
    ff.play(0, 0, t0);
    assert_eq!(
        ff.poll(t0),
        Some(Rumble::new(0x8000, 0x2000)),
        "the other remains"
    );
}
