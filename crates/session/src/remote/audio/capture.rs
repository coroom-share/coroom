use std::time::Instant;

use coroom_audio::codec::Profile;
use coroom_audio::{AudioConfig, AudioSource, MAX_FRAME_SAMPLES};
use coroom_transport::proto::media::Track;
use tracing::debug;

use super::super::{Core, lock};
use super::redundancy::copies_for_loss;
use super::sealer::{Sealer, frames_of, read_packet};
use super::{AudioOut, realtime};
use crate::latency::{AudioSide, AudioStage, AudioTimeline, AudioTrack};
use crate::remote::SessionWarning;

const LOSS_REFRESH: u32 = 50;

pub(crate) fn game_capture_loop(
    core: &Core,
    mut source: Box<dyn AudioSource>,
    bitrate: u32,
    frame_ms: u8,
    out: &dyn AudioOut,
) {
    realtime("audio-cap");
    if let Err(err) = source.start(&AudioConfig::game()) {
        core.warn_with(SessionWarning::NoGameAudio, err);
        return;
    }
    let mut sealer = match Sealer::new(core, Profile::Game, Track::Audio, bitrate) {
        Ok(sealer) => sealer,
        Err(err) => {
            core.warn_with(SessionWarning::NoGameAudio, err);
            return;
        }
    };
    debug!(source = %source.describe(), "game audio");
    let frames = frames_of(frame_ms);
    let mut packets = 0u32;
    let mut frame = Vec::with_capacity(MAX_FRAME_SAMPLES);
    let mut pcm = Vec::with_capacity(MAX_FRAME_SAMPLES * 2);
    while !core.shared.stopping() {
        let filter = lock(&core.game_filter).take();
        if let Some(filter) = filter {
            if source.set_app_filter(&filter) {
                debug!(source = %source.describe(), "game audio changed");
            } else {
                core.warn(SessionWarning::GameAudioMixed);
            }
        }
        let captured_at = match read_packet(source.as_mut(), frames, &mut frame, &mut pcm) {
            Ok(at) => at,
            Err(err) => {
                core.warn_with(SessionWarning::GameAudioStopped, err);
                break;
            }
        };
        if !out.has_targets(Track::Audio) {
            continue;
        }
        if packets.is_multiple_of(LOSS_REFRESH) {
            let loss = out.loss();
            let copies = copies_for_loss(loss);
            if copies != sealer.copies {
                tracing::info!(
                    copies,
                    loss_percent = loss.map(|loss| (loss * 1000.0).round() / 10.0),
                    "game audio redundancy"
                );
                sealer.copies = copies;
            }
        }
        packets = packets.wrapping_add(1);
        let mut timeline = AudioTimeline::default();
        timeline.mark(AudioStage::Captured, captured_at);
        let capture_us = out.host_us(captured_at).unwrap_or(0) as u32;
        let seq = sealer.seq;
        match sealer.seal(&pcm, frames, capture_us, 0, &mut timeline) {
            Ok(sealed) => {
                if out.send(Track::Audio, seq, sealed) {
                    timeline.mark(AudioStage::Sent, Instant::now());
                    core.ledger
                        .record_audio(AudioTrack::Game, AudioSide::Sender, timeline);
                    core.ledger.record_audio_sent(AudioTrack::Game, 1);
                }
            }
            Err(err) => debug!(error = %err, "game frame not sent"),
        }
    }
    source.stop();
}
