use std::sync::atomic::Ordering;
use std::time::Duration;

use coroom_audio::AudioError;
use coroom_audio::synthetic::ToneSource;

use super::super::{AudioIssue, DeviceSwitchError};
use super::support::{FlakyMic, issues, spawn_voice, test_core, wait_for};

#[test]
fn a_lost_mic_waits_for_another_one_instead_of_ending_the_voice() {
    let core = test_core();
    let control = core.audio.clone();
    let (out, handle) = spawn_voice(&core, Box::new(FlakyMic::new(false, 20)));
    wait_for("the notice", || !control.voice_enabled());
    let sent = out.sent.load(Ordering::Acquire);
    assert!(sent > 0 && sent <= 20, "{sent}");
    assert_eq!(issues(&core), [AudioIssue::MicLost(AudioError::DeviceLost)]);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        out.sent.load(Ordering::Acquire),
        sent,
        "nothing goes out without a microphone"
    );
    assert!(issues(&core).is_empty(), "notified only once");
    assert!(control.inner.mic_running.load(Ordering::Acquire));
    assert_eq!(
        control.replace_mic(Box::new(FlakyMic::new(true, u32::MAX))),
        Err(DeviceSwitchError::Open(AudioError::NoSuchDevice(
            "Example microphone".into()
        )))
    );
    assert_eq!(
        control.replace_mic(Box::new(ToneSource::new(550.0, 1))),
        Ok(())
    );
    assert!(control.voice_enabled());
    wait_for("the voice again", || {
        out.sent.load(Ordering::Acquire) > sent + 5
    });
    core.shared.finish(None);
    handle.join().expect("voice-cap");
    assert!(!control.inner.mic_running.load(Ordering::Acquire));
    assert_eq!(
        control.replace_mic(Box::new(ToneSource::new(550.0, 1))),
        Err(DeviceSwitchError::NotRunning),
        "with the session over"
    );
}

#[test]
fn a_mic_that_never_opened_can_be_replaced_in_the_room() {
    let core = test_core();
    let control = core.audio.clone();
    let (out, handle) = spawn_voice(&core, Box::new(FlakyMic::new(true, u32::MAX)));
    wait_for("the notice", || !control.voice_enabled());
    wait_for("the thread running", || {
        control.inner.mic_running.load(Ordering::Acquire)
    });
    assert!(matches!(
        issues(&core).as_slice(),
        [AudioIssue::MicUnavailable(AudioError::NoSuchDevice(_))]
    ));
    assert_eq!(out.sent.load(Ordering::Acquire), 0);
    assert_eq!(
        control.replace_mic(Box::new(ToneSource::new(550.0, 1))),
        Ok(())
    );
    wait_for("the voice", || out.sent.load(Ordering::Acquire) > 5);
    assert!(control.voice_enabled());
    control.set_mic_gain(0.0);
    wait_for("muted", || !control.speaking());
    let muted = out.sent.load(Ordering::Acquire);
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        out.sent.load(Ordering::Acquire) <= muted + 1,
        "at most the final DTX frame"
    );
    core.shared.finish(None);
    handle.join().expect("voice-cap");
}

#[test]
fn the_noise_quality_changes_in_the_room_without_stopping_the_voice() {
    use coroom_audio::processing::NoiseQuality;

    let core = test_core();
    let control = core.audio.clone();
    let (out, handle) = spawn_voice(&core, Box::new(ToneSource::new(550.0, 1)));
    wait_for("the voice", || out.sent.load(Ordering::Acquire) > 5);
    assert_eq!(control.set_noise_quality(NoiseQuality::Basic), Ok(()));
    wait_for("the change picked up", || {
        !control.inner.new_noise.waiting()
    });
    let sent = out.sent.load(Ordering::Acquire);
    wait_for("the voice after it", || {
        out.sent.load(Ordering::Acquire) > sent + 5
    });
    core.shared.finish(None);
    handle.join().expect("voice-cap");
}
