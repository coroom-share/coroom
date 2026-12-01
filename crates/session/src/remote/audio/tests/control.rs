use std::sync::atomic::Ordering;

use coroom_audio::synthetic::{CaptureSink, ToneSource};

use super::super::slots::MUTED_SLOTS;
use super::super::voice::sends_voice;
use super::super::{AudioControl, DeviceSwitchError, MAX_VOICE_GAIN, extend_us, talker_label};

#[test]
fn microseconds_extend_around_the_reference() {
    assert_eq!(extend_us(5_000_000, 4_990_000), 4_990_000);
    let reference = (1u64 << 32) + 1_000;
    assert_eq!(extend_us(reference, u32::MAX - 999), (1u64 << 32) - 1_000);
    assert_eq!(extend_us(1_000, 2_000), 2_000);
    assert_eq!(extend_us(0, u32::MAX), 0, "never negative");
}

#[test]
fn the_control_reads_as_text() {
    let control = AudioControl::default();
    assert_eq!(control.status_label(), "no microphone");
    control.set_voice_enabled(true);
    assert_eq!(control.status_label(), "no voice permission");
    control.set_voice_allowed(true);
    assert_eq!(control.status_label(), "microphone open (voice activity)");
    assert!(control.toggle_mic());
    assert_eq!(control.status_label(), "microphone muted");
    assert!(!control.toggle_mic());
    control.set_push_to_talk(true);
    assert_eq!(control.status_label(), "push to talk");
    assert!(control.toggle_game());
    assert!(control.status_label().ends_with("game muted"));
    control.set_talker(3, true);
    control.set_talker(0, true);
    assert_eq!(control.talkers(), vec![0, 3]);
    control.set_talker(3, false);
    assert_eq!(talker_label(control.talkers()[0]), "host");
    assert_eq!(talker_label(2), "guest 2");
    assert!(control.set_speaking(true) && !control.set_speaking(true));
}

#[test]
fn muted_voices_live_in_atomic_slots() {
    let control = AudioControl::default();
    assert!(!control.voice_muted(7));
    control.set_voice_muted(7, true);
    control.set_voice_muted(7, true);
    control.set_voice_muted(u32::MAX, true);
    assert!(control.voice_muted(7) && control.voice_muted(u32::MAX));
    assert!(
        !control.voice_muted(0),
        "source 0 is not mistaken for a free slot"
    );
    control.set_voice_muted(0, true);
    assert!(control.voice_muted(0));
    control.set_voice_muted(7, false);
    assert!(!control.voice_muted(7) && control.voice_muted(0));
    let used = control
        .inner
        .muted_voices
        .iter()
        .filter(|slot| slot.load(Ordering::Relaxed) != 0)
        .count();
    assert_eq!(used, 2);
    for source in 100..100 + MUTED_SLOTS as u32 {
        control.set_voice_muted(source, true);
    }
    assert!(!control.voice_muted(100 + MUTED_SLOTS as u32 - 2));
    control.set_voice_muted(0, false);
    control.set_voice_muted(999, true);
    assert!(control.voice_muted(999));
}

#[test]
fn the_mic_gain_and_device_swaps_wait_for_their_thread() {
    let control = AudioControl::default();
    assert_eq!(control.mic_gain(), 1.0, "normal at start");
    control.set_mic_gain(1.5);
    assert_eq!(control.mic_gain(), 1.5);
    control.set_mic_gain(9.0);
    assert_eq!(control.mic_gain(), MAX_VOICE_GAIN, "clamped");
    control.set_mic_gain(f32::NAN);
    assert_eq!(control.mic_gain(), 1.0, "non-finite counts as normal");
    assert_eq!(
        control.replace_mic(Box::new(ToneSource::new(440.0, 1))),
        Err(DeviceSwitchError::NotRunning)
    );
    assert!(control.inner.new_mic.take().is_none());
    assert_eq!(control.speaker_format(), None, "nothing to imitate");
    assert_eq!(
        control.replace_speaker(Box::new(CaptureSink::new(2))),
        Err(DeviceSwitchError::NotRunning)
    );
    assert!(control.inner.new_speaker.take().is_none());
}

#[test]
fn a_zero_voice_volume_counts_as_muted() {
    let control = AudioControl::default();
    control.set_voice_allowed(true);
    assert!(sends_voice(&control, true));
    assert!(!sends_voice(&control, false), "the VAD hears nothing");
    control.set_mic_gain(0.0);
    assert!(
        !sends_voice(&control, true),
        "at zero nothing is sent nor said"
    );
    control.set_mic_gain(0.05);
    assert!(sends_voice(&control, true));
    control.set_push_to_talk(true);
    assert!(!sends_voice(&control, true), "without the key pressed");
    control.set_talk_pressed(true);
    assert!(sends_voice(&control, false));
    control.set_mic_gain(0.0);
    assert!(
        !sends_voice(&control, false),
        "not even with the key pressed"
    );
    control.set_mic_gain(1.0);
    control.set_mic_muted(true);
    assert!(!sends_voice(&control, true));
    control.set_mic_muted(false);
    control.set_voice_allowed(false);
    assert!(!sends_voice(&control, true));
}
