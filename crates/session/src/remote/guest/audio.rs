use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use coroom_audio::processing::VoiceProcessor;
use coroom_transport::PeerConnection;
use coroom_transport::media::audio_datagram;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::{ObjectHeader, Track};

use super::super::audio::{
    AudioOut, AudioReader, GuestAudio, Packet, Player, TalkMode, extend_us, packet_channel,
    play_loop, voice_capture_loop,
};
use super::super::{Core, lock};
use super::{Threads, spawn_error};
use crate::SessionError;
use crate::latency::AudioTrack;
use crate::loopback::spawn_stage;
use crate::remote::SessionWarning;

pub(super) fn start_audio(
    core: &Arc<Core>,
    guest_audio: GuestAudio,
    threads: &mut Threads,
) -> Result<(), SessionError> {
    let control = core.audio.clone();
    control.set_game_muted(guest_audio.mute_game);
    let frame_ms = if guest_audio.frame_ms >= 20 { 20 } else { 10 };
    let processor = guest_audio.voice.as_ref().and_then(|voice| {
        let options = voice
            .processing
            .without_platform(voice.mic.platform_processing());
        VoiceProcessor::new(options)
            .map_err(|err| core.warn_with(SessionWarning::NoVoiceProcessing, err))
            .ok()
    });
    let render = processor
        .as_ref()
        .filter(|processor| processor.echo_cancellation())
        .map(VoiceProcessor::render_feed);
    if let Some(speaker) = guest_audio.speaker {
        let (tx, rx) = packet_channel();
        *lock(&core.audio_tx) = Some(tx);
        let (thread_core, control) = (Arc::clone(core), control.clone());
        let handle = spawn_stage(&core.shared, "audio-play", move || {
            let clock = Arc::clone(&thread_core);
            let to_local = move |capture_us: u32| {
                let receiver = lock(&clock.link).receiver.clone()?;
                let now = receiver.remote_us(Instant::now())?;
                receiver.remote_instant(extend_us(now, capture_us))
            };
            let player = Player {
                sink: speaker,
                control,
                render,
                av_sync: true,
            };
            play_loop(&thread_core, player, rx, to_local);
            Ok(())
        })
        .map_err(spawn_error)?;
        threads.push(("audio-play", handle));
    }
    if let (Some(voice), Some(processor)) = (guest_audio.voice, processor) {
        control.set_voice_enabled(true);
        control.set_push_to_talk(voice.talk == TalkMode::PushToTalk);
        let out = GuestAudioOut {
            core: Arc::clone(core),
        };
        let thread_core = Arc::clone(core);
        let handle = spawn_stage(&core.shared, "voice-cap", move || {
            voice_capture_loop(&thread_core, voice, processor, frame_ms, &control, &out);
            Ok(())
        })
        .map_err(spawn_error)?;
        threads.push(("voice-cap", handle));
    }
    Ok(())
}

struct GuestAudioOut {
    core: Arc<Core>,
}

impl AudioOut for GuestAudioOut {
    fn send(&self, track: Track, seq: u32, sealed: &[u8]) -> bool {
        let Some(connection) = lock(&self.core.link).connection.clone() else {
            return false;
        };
        let epoch = self.core.epoch.load(Ordering::Acquire) as u16;
        audio_datagram(track, seq, epoch, sealed)
            .is_some_and(|datagram| connection.send_datagram(datagram).is_ok())
    }

    fn has_targets(&self, _track: Track) -> bool {
        lock(&self.core.link).connection.is_some()
    }

    fn host_us(&self, at: Instant) -> Option<u64> {
        lock(&self.core.link).receiver.clone()?.remote_us(at)
    }

    fn speaking(&self, speaking: bool) {
        if let Some(control) = lock(&self.core.link).control.clone() {
            let _ = control.send(&ControlMessage::VoiceState { guest: 0, speaking });
        }
    }
}

pub(super) fn audio_receiver(
    core: &Arc<Core>,
    connection: PeerConnection,
    playing: Arc<AtomicBool>,
) -> Result<AudioReader, String> {
    let mut decryptor = core.ring.decryptor();
    let mut plain = Vec::with_capacity(2048);
    let thread_core = Arc::clone(core);
    AudioReader::spawn(core, connection, move |datagram| {
        let core = &thread_core;
        if !playing.load(Ordering::Acquire) {
            return;
        }
        let arrived = Instant::now();
        let Ok((header, payload)) = ObjectHeader::parse_datagram(&datagram) else {
            return;
        };
        let track = match header.track {
            Track::Audio => AudioTrack::Game,
            Track::Voice => AudioTrack::Voice,
            _ => return,
        };
        let source = if core.sframe {
            match decryptor.decrypt_into(payload, &mut plain) {
                Ok((info, _)) if info.track == header.track as u8 => info.sender_leaf,
                _ => return,
            }
        } else {
            plain.clear();
            plain.extend_from_slice(payload);
            core.host_leaf.load(Ordering::Acquire)
        };
        let accept = match track {
            AudioTrack::Game => source == core.host_leaf.load(Ordering::Acquire),
            AudioTrack::Voice => source != core.own_leaf.load(Ordering::Acquire) || !core.sframe,
        };
        if accept && let Some(tx) = lock(&core.audio_tx).as_ref() {
            for packet in Packet::parse_all(track, source, &plain, arrived)
                .into_iter()
                .flatten()
            {
                let _ = tx.try_send(packet);
            }
        }
    })
}
