use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use bytes::Bytes;
use coroom_audio::processing::VoiceProcessor;
use coroom_transport::media::audio_datagram;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::Track;

use super::links::Links;
use crate::loopback::{PipelineError, spawn_stage};
use crate::remote::SessionWarning;
use crate::remote::audio::{
    AudioOut, DEFAULT_GAME_BITRATE, HostAudio, Player, TalkMode, extend_us, game_capture_loop,
    packet_channel, play_loop, voice_capture_loop,
};
use crate::remote::{Core, lock};
use crate::{GuestId, SessionError};

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AudioInfo {
    pub(super) game: Option<(u32, u8)>,
    pub(super) voice: Option<(u32, u8)>,
}

pub(super) fn start_audio(
    core: &Arc<Core>,
    links: &Arc<std::sync::Mutex<Links>>,
    host_audio: HostAudio,
    threads: &mut Vec<(&'static str, std::thread::JoinHandle<()>)>,
) -> Result<AudioInfo, SessionError> {
    let spawn_error = |err: PipelineError| SessionError::Media(err.to_string());
    let control = core.audio.clone();
    control.set_voice_allowed(true);
    let frame_ms = if host_audio.frame_ms >= 20 { 20 } else { 10 };
    let out = Arc::new(HostAudioOut {
        core: Arc::clone(core),
        links: Arc::clone(links),
    });
    let processor = host_audio.voice.as_ref().and_then(|voice| {
        let options = voice
            .processing
            .without_platform(voice.mic.platform_processing());
        VoiceProcessor::new(options)
            .inspect_err(|err| core.warn_with(SessionWarning::NoVoiceProcessing, err))
            .ok()
    });
    let render = processor
        .as_ref()
        .filter(|processor| processor.echo_cancellation())
        .map(VoiceProcessor::render_feed);
    let mut info = AudioInfo::default();
    if let Some(speaker) = host_audio.speaker {
        let (tx, rx) = packet_channel();
        *lock(&core.audio_tx) = Some(tx);
        let (thread_core, control) = (Arc::clone(core), control.clone());
        let handle = spawn_stage(&core.shared, "audio-play", move || {
            let clock = Arc::clone(&thread_core);
            let to_local = move |capture_us: u32| {
                let full = extend_us(clock.clock_us(Instant::now()), capture_us);
                clock.clock_origin.checked_add(Duration::from_micros(full))
            };
            let player = Player {
                sink: speaker,
                control,
                render,
                av_sync: false,
            };
            play_loop(&thread_core, player, rx, to_local);
            Ok(())
        })
        .map_err(spawn_error)?;
        threads.push(("audio-play", handle));
    }
    if let Some(game) = host_audio.game {
        let bitrate = match host_audio.game_bitrate {
            0 => DEFAULT_GAME_BITRATE,
            bitrate => bitrate,
        };
        info.game = Some((bitrate, frame_ms));
        core.game_audio.store(true, Ordering::Release);
        let (thread_core, out) = (Arc::clone(core), Arc::clone(&out));
        let handle = spawn_stage(&core.shared, "audio-cap", move || {
            game_capture_loop(&thread_core, game, bitrate, frame_ms, out.as_ref());
            Ok(())
        })
        .map_err(spawn_error)?;
        threads.push(("audio-cap", handle));
    }
    if let (Some(voice), Some(processor)) = (host_audio.voice, processor) {
        control.set_voice_enabled(true);
        control.set_push_to_talk(voice.talk == TalkMode::PushToTalk);
        info.voice = Some((voice.bitrate, frame_ms));
        let (thread_core, out) = (Arc::clone(core), Arc::clone(&out));
        let handle = spawn_stage(&core.shared, "voice-cap", move || {
            voice_capture_loop(
                &thread_core,
                voice,
                processor,
                frame_ms,
                &control,
                out.as_ref(),
            );
            Ok(())
        })
        .map_err(spawn_error)?;
        threads.push(("voice-cap", handle));
    }
    Ok(info)
}

pub(super) fn track_flows(track: Track, sharing: bool) -> bool {
    track != Track::Audio || sharing
}

struct HostAudioOut {
    core: Arc<Core>,
    links: Arc<std::sync::Mutex<Links>>,
}

pub(super) fn voice_permitted(core: &Core, out: &mut Vec<GuestId>) {
    out.clear();
    out.extend(
        lock(&core.guests)
            .values()
            .filter(|status| status.permissions.voice)
            .map(|status| status.guest),
    );
}

pub(super) fn send_to(links: &Links, datagram: &Bytes, exclude: Option<GuestId>) -> bool {
    let mut sent = false;
    for (guest, link) in &links.guests {
        if Some(*guest) != exclude
            && link
                .sender
                .connection()
                .send_datagram(datagram.clone())
                .is_ok()
        {
            sent = true;
        }
    }
    sent
}

impl AudioOut for HostAudioOut {
    fn send(&self, track: Track, seq: u32, sealed: &[u8]) -> bool {
        let epoch = self.core.epoch.load(Ordering::Acquire) as u16;
        let Some(datagram) = audio_datagram(track, seq, epoch, sealed) else {
            return false;
        };
        if !track_flows(track, self.core.shared.sharing()) {
            return false;
        }
        send_to(&lock(&self.links), &datagram, None)
    }

    fn has_targets(&self, track: Track) -> bool {
        track_flows(track, self.core.shared.sharing()) && lock(&self.links).connected() > 0
    }

    fn host_us(&self, at: Instant) -> Option<u64> {
        Some(self.core.clock_us(at))
    }

    fn loss(&self) -> Option<f64> {
        lock(&self.links)
            .senders()
            .iter()
            .filter_map(|sender| sender.path_loss())
            .reduce(f64::max)
    }

    fn speaking(&self, speaking: bool) {
        self.core.audio.set_talker(0, speaking);
        let message = ControlMessage::VoiceState { guest: 0, speaking };
        for (_, control) in lock(&self.links).guest_controls() {
            let _ = control.send(&message);
        }
    }
}
