use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use coroom_audio::synthetic::CaptureSink;
use coroom_audio::{AudioConfig, AudioError, AudioFormat, AudioSink, Render};

use super::super::super::SessionEvent;
use super::super::{AudioIssue, DeviceSwitchError, Player, packet_channel, play_loop};
use super::support::{issues, test_core, wait_for};

struct FlakySpeaker {
    sink: CaptureSink,
    fail_start: bool,
    lost: Arc<AtomicBool>,
}

impl FlakySpeaker {
    fn fail(&self) -> Result<(), AudioError> {
        if self.fail_start {
            return Err(AudioError::NoSuchDevice("Example output".into()));
        }
        Ok(())
    }

    fn lost(&self) -> Result<(), AudioError> {
        if self.lost.load(Ordering::Acquire) {
            return Err(AudioError::DeviceLost);
        }
        Ok(())
    }
}

impl AudioSink for FlakySpeaker {
    fn format(&self) -> AudioFormat {
        self.sink.format()
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.fail()?;
        self.sink.start(config)
    }

    fn wait_ready(&mut self) -> Result<(), AudioError> {
        self.lost()?;
        self.sink.wait_ready()
    }

    fn write(&mut self, samples: &[i16]) -> Result<coroom_audio::Played, AudioError> {
        self.sink.write(samples)
    }

    fn supports_pull(&self) -> bool {
        self.sink.supports_pull()
    }

    fn start_pull(&mut self, config: &AudioConfig, render: Render) -> Result<(), AudioError> {
        self.fail()?;
        self.sink.start_pull(config, render)
    }

    fn check(&mut self) -> Result<(), AudioError> {
        self.lost()?;
        self.sink.check()
    }

    fn stop(&mut self) {
        self.sink.stop();
    }
}

fn a_lost_speaker_can_be_replaced(pull: bool, never_opened: bool) {
    let core = test_core();
    let control = core.audio.clone();
    let lost = Arc::new(AtomicBool::new(false));
    let sink = |fail_start: bool| {
        let sink = CaptureSink::new(2);
        FlakySpeaker {
            sink: if pull { sink } else { sink.pushed() },
            fail_start,
            lost: Arc::clone(&lost),
        }
    };
    let (packets_tx, packets) = packet_channel();
    let thread_core = Arc::clone(&core);
    let player = Player {
        sink: Box::new(sink(never_opened)),
        control: control.clone(),
        render: None,
        av_sync: false,
    };
    let handle = std::thread::spawn(move || {
        play_loop(&thread_core, player, packets, |_| None);
    });
    wait_for("playback", || control.speaker_format().is_some());
    if never_opened {
        wait_for("the notice", || {
            matches!(
                core.events_rx.try_recv(),
                Ok(SessionEvent::Audio(AudioIssue::SpeakerUnavailable(_)))
            )
        });
    } else {
        lost.store(true, Ordering::Release);
        wait_for("the notice", || {
            matches!(
                core.events_rx.try_recv(),
                Ok(SessionEvent::Audio(AudioIssue::SpeakerLost(
                    AudioError::DeviceLost
                )))
            )
        });
    }
    assert!(control.speaker_format().is_some(), "playback goes on");
    lost.store(false, Ordering::Release);
    assert_eq!(
        control.replace_speaker(Box::new(sink(true))),
        Err(DeviceSwitchError::Open(AudioError::NoSuchDevice(
            "Example output".into()
        )))
    );
    let other = sink(false);
    let tape = other.sink.recording();
    assert_eq!(control.replace_speaker(Box::new(other)), Ok(()));
    wait_for("the new output", || {
        tape.lock().map(|r| r.samples.len()).unwrap_or(0) > 4_800
    });
    assert!(issues(&core).is_empty(), "{:?}", issues(&core));
    drop(packets_tx);
    core.shared.finish(None);
    handle.join().expect("audio-play");
    assert_eq!(control.speaker_format(), None);
    assert_eq!(
        control.replace_speaker(Box::new(sink(false))),
        Err(DeviceSwitchError::NotRunning)
    );
}

#[test]
fn a_lost_speaker_can_be_replaced_on_demand() {
    a_lost_speaker_can_be_replaced(true, false);
}

#[test]
fn a_lost_speaker_can_be_replaced_with_the_queue() {
    a_lost_speaker_can_be_replaced(false, false);
}

#[test]
fn a_speaker_that_never_opened_can_be_replaced() {
    a_lost_speaker_can_be_replaced(true, true);
    a_lost_speaker_can_be_replaced(false, true);
}
