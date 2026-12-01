use std::sync::atomic::Ordering;

use coroom_audio::synthetic::ToneSource;

use super::super::fallback::Defaults;
use super::support::{FlakyMic, spawn_voice, test_core, wait_for};
use crate::remote::{Core, SessionEvent, Trouble};

fn troubles(core: &Core, into: &mut Vec<(Trouble, bool)>) {
    into.extend(core.events_rx.try_iter().filter_map(|event| match event {
        SessionEvent::Trouble { trouble, active } => Some((trouble, active)),
        _ => None,
    }));
}

fn lost(fell_back: bool, active: bool) -> (Trouble, bool) {
    (
        Trouble::AudioDeviceLost {
            output: false,
            fell_back,
        },
        active,
    )
}

#[test]
fn a_lost_mic_falls_back_to_the_system_default_until_the_user_chooses() {
    let core = test_core();
    let control = core.audio.clone();
    control.set_defaults(Defaults {
        mic: Some(|| Ok(Box::new(ToneSource::new(440.0, 1)))),
        output: None,
    });
    let (out, handle) = spawn_voice(&core, Box::new(FlakyMic::new(false, 20)));
    let mut seen = Vec::new();
    wait_for("the fallback", || {
        troubles(&core, &mut seen);
        seen.contains(&lost(true, true))
    });
    assert_eq!(
        seen,
        [lost(false, true), lost(true, true)],
        "lost, then fell back"
    );
    let sent = out.sent.load(Ordering::Acquire);
    wait_for("voice on the default device", || {
        out.sent.load(Ordering::Acquire) > sent + 5
    });
    assert_eq!(
        control.replace_mic(Box::new(ToneSource::new(550.0, 1))),
        Ok(())
    );
    seen.clear();
    wait_for("the notice goes away", || {
        troubles(&core, &mut seen);
        !seen.is_empty()
    });
    assert_eq!(seen, [lost(true, false)]);
    core.shared.finish(None);
    handle.join().expect("voice-cap");
}

#[test]
fn without_a_default_the_loss_stays_and_says_so() {
    let core = test_core();
    let (_out, handle) = spawn_voice(&core, Box::new(FlakyMic::new(false, 20)));
    let mut seen = Vec::new();
    wait_for("the notice", || {
        troubles(&core, &mut seen);
        !seen.is_empty()
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    troubles(&core, &mut seen);
    assert_eq!(seen, [lost(false, true)]);
    core.shared.finish(None);
    handle.join().expect("voice-cap");
}
