use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_audio::codec::Profile;
use coroom_audio::processing::VoiceProcessor;
use coroom_audio::{AudioConfig, MAX_FRAME_SAMPLES, SAMPLES_PER_CHANNEL};
use coroom_transport::proto::audio::AudioHeader;
use coroom_transport::proto::media::Track;
use tracing::debug;

use super::super::Core;
use super::fallback::{device_adopted, device_lost};
use super::sealer::{Sealer, frames_of, read_packet};
use super::slots::RunningFlag;
use super::{AudioControl, AudioIssue, AudioOut, DEAD_DEVICE_POLL, VoiceInput, realtime, report};
use crate::latency::{AudioSide, AudioStage, AudioTimeline, AudioTrack};
use crate::remote::SessionWarning;

pub(super) fn sends_voice(control: &AudioControl, voice: bool) -> bool {
    let wants = if control.push_to_talk() {
        control.inner.talk_pressed.load(Ordering::Acquire)
    } else {
        voice
    };
    wants && !control.mic_muted() && control.voice_allowed() && control.mic_gain() > 0.0
}

pub(crate) fn voice_capture_loop(
    core: &Core,
    mut input: VoiceInput,
    mut processor: VoiceProcessor,
    frame_ms: u8,
    control: &AudioControl,
    out: &dyn AudioOut,
) {
    let mut sealer = match Sealer::new(core, Profile::Voice, Track::Voice, input.bitrate) {
        Ok(sealer) => sealer,
        Err(err) => {
            core.warn_with(SessionWarning::NoVoice, err);
            control.set_voice_enabled(false);
            return;
        }
    };
    let _running = RunningFlag::new(&control.inner.mic_running);
    let mut live = match input.mic.start(&AudioConfig::voice()) {
        Ok(()) => true,
        Err(err) => {
            report(core, AudioIssue::MicUnavailable(err));
            device_lost(core, control, false);
            control.set_voice_enabled(false);
            false
        }
    };
    realtime("voice-cap");
    debug!(mic = %input.mic.describe(), processing = processor.backend(), "voice");
    let frames = frames_of(frame_ms);
    let mut frame = Vec::with_capacity(MAX_FRAME_SAMPLES);
    let mut pcm = Vec::with_capacity(MAX_FRAME_SAMPLES * 2);
    let mut talking = false;
    while !core.shared.stopping() {
        if let Some(stage) = control.inner.new_noise.take() {
            let quality = stage.quality();
            match processor.set_noise(stage) {
                Ok(()) => debug!(
                    ?quality,
                    processing = processor.backend(),
                    "noise suppression"
                ),
                Err(err) => debug!(error = %err, "noise suppression not changed"),
            }
        }
        if let Some((mic, back)) = control.inner.new_mic.take() {
            debug!(mic = %mic.describe(), "microphone switched while running");
            let old = std::mem::replace(&mut input.mic, mic);
            let _ = back.try_send(old);
            device_adopted(core, control, false);
            if !live {
                live = true;
                control.set_voice_enabled(true);
            }
        }
        if !live {
            std::thread::sleep(DEAD_DEVICE_POLL);
            continue;
        }
        let captured_at = match read_packet(input.mic.as_mut(), frames, &mut frame, &mut pcm) {
            Ok(at) => at,
            Err(err) => {
                report(core, AudioIssue::MicLost(err));
                device_lost(core, control, false);
                input.mic.stop();
                live = false;
                control.set_voice_enabled(false);
                if talking || control.speaking() {
                    talking = false;
                    if control.set_speaking(false) {
                        out.speaking(false);
                    }
                }
                continue;
            }
        };
        let mut timeline = AudioTimeline::default();
        timeline.mark(AudioStage::Captured, captured_at);
        let mut voice = false;
        for chunk in pcm.as_chunks_mut::<{ SAMPLES_PER_CHANNEL }>().0 {
            match processor.process(chunk) {
                Ok(result) => voice |= result.speaking,
                Err(err) => debug!(error = %err, "voice processing"),
            }
        }
        let gain = control.mic_gain();
        if gain != 1.0 {
            for sample in pcm.iter_mut() {
                *sample = (f32::from(*sample) * gain).clamp(-32768.0, 32767.0) as i16;
            }
        }
        timeline.mark(AudioStage::Processed, Instant::now());
        let now_talking = sends_voice(control, voice);
        if control.set_speaking(now_talking) {
            out.speaking(now_talking);
        }
        let send = now_talking || talking;
        let flags = if now_talking { 0 } else { AudioHeader::DTX };
        talking = now_talking;
        if !send || !out.has_targets(Track::Voice) {
            continue;
        }
        let Some(host_us) = out.host_us(captured_at) else {
            continue;
        };
        let seq = sealer.seq;
        match sealer.seal(&pcm, frames, host_us as u32, flags, &mut timeline) {
            Ok(sealed) => {
                if out.send(Track::Voice, seq, sealed) {
                    timeline.mark(AudioStage::Sent, Instant::now());
                    core.ledger
                        .record_audio(AudioTrack::Voice, AudioSide::Sender, timeline);
                    core.ledger.record_audio_sent(AudioTrack::Voice, 1);
                }
            }
            Err(err) => debug!(error = %err, "voice frame not sent"),
        }
    }
    if control.set_speaking(false) {
        out.speaking(false);
    }
    input.mic.stop();
}
