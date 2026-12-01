use std::sync::atomic::Ordering;

use super::super::slots::GAIN_SLOTS;
use super::super::{AudioControl, GAME_SOURCE, MAX_VOICE_GAIN};

#[test]
fn voice_gains_live_in_atomic_slots() {
    let control = AudioControl::default();
    assert_eq!(control.voice_gain(7), 1.0, "untouched, normal volume");
    control.set_voice_gain(7, 2.0);
    control.set_voice_gain(u32::MAX, 0.5);
    assert_eq!(
        (control.voice_gain(7), control.voice_gain(u32::MAX)),
        (2.0, 0.5)
    );
    assert_eq!(
        control.voice_gain(0),
        1.0,
        "source 0 is not mistaken for a free slot"
    );
    control.set_voice_gain(0, 0.0);
    assert_eq!(control.voice_gain(0), 0.0, "nor at zero volume");
    control.set_voice_gain(9, 5.0);
    assert_eq!(control.voice_gain(9), MAX_VOICE_GAIN);
    control.set_voice_gain(9, -1.0);
    assert_eq!(control.voice_gain(9), 0.0);
    control.set_voice_gain(9, f32::NAN);
    assert_eq!(control.voice_gain(9), 1.0);
    let used = || {
        control
            .inner
            .voice_gains
            .iter()
            .filter(|slot| slot.load(Ordering::Relaxed) != 0)
            .count()
    };
    assert_eq!(used(), 3);
    control.set_voice_gain(7, 1.5);
    assert_eq!((control.voice_gain(7), used()), (1.5, 3));
    control.set_voice_gain(7, 1.0);
    assert_eq!((control.voice_gain(7), used()), (1.0, 2));
    for source in 100..100 + GAIN_SLOTS as u32 {
        control.set_voice_gain(source, 0.25);
    }
    assert_eq!(control.voice_gain(100 + GAIN_SLOTS as u32 - 2), 1.0);
    control.set_voice_gain(0, 1.0);
    control.set_voice_gain(999, 0.75);
    assert_eq!(control.voice_gain(999), 0.75);
    control.set_voice_muted(999, true);
    assert!(control.voice_muted(999));
    assert_eq!(control.voice_gain(999), 0.75);
}

#[test]
fn the_game_gain_lives_in_an_atomic_apart_from_its_mute() {
    let control = AudioControl::default();
    assert_eq!(control.game_gain(), 1.0, "untouched, normal volume");
    control.set_game_gain(0.5);
    assert_eq!(control.game_gain(), 0.5);
    control.set_game_gain(0.0);
    assert_eq!(control.game_gain(), 0.0, "zero is not mistaken for normal");
    control.set_game_gain(5.0);
    assert_eq!(control.game_gain(), MAX_VOICE_GAIN);
    control.set_game_gain(-1.0);
    assert_eq!(control.game_gain(), 0.0);
    control.set_game_gain(f32::NAN);
    assert_eq!(control.game_gain(), 1.0);
    control.set_game_gain(f32::INFINITY);
    assert_eq!(control.game_gain(), 1.0);
    control.set_game_gain(1.5);
    assert!(control.toggle_game());
    assert!(control.game_muted());
    assert_eq!(control.game_gain(), 1.5);
    control.set_game_muted(false);
    assert_eq!(control.game_gain(), 1.5);
    control.set_game_gain(0.0);
    assert!(!control.game_muted(), "at zero it is still not muted");
    assert_eq!(control.voice_gain(GAME_SOURCE), 1.0);
}
