use std::time::Instant;

use coroom_audio::codec::{OpusDecoder, Profile, Recovery, packet_samples};
use coroom_audio::jitter::{JitterBuffer, Pop};
use coroom_audio::{MAX_FRAME_SAMPLES, SAMPLES_PER_CHANNEL};
use coroom_transport::proto::audio::AudioHeader;

use super::Packet;
use crate::latency::AudioTrack;

pub(super) struct Stream {
    pub(super) track: AudioTrack,
    pub(super) source: u32,
    pub(super) channels: u16,
    pub(super) jitter: JitterBuffer,
    decoder: OpusDecoder,
    pub(super) pcm: [i16; MAX_FRAME_SAMPLES * 2],
    pending: usize,
    pending_capture: Option<u32>,
    pub(super) last_packet: Instant,
}

#[derive(Clone, Copy)]
pub(super) struct Heard {
    pub(super) track: AudioTrack,
    pub(super) capture_us: Option<u32>,
    pub(super) arrived: Option<Instant>,
}

impl Heard {
    fn concealed(track: AudioTrack) -> Self {
        Self {
            track,
            capture_us: None,
            arrived: None,
        }
    }
}

pub(super) fn profile_of(track: AudioTrack) -> Profile {
    match track {
        AudioTrack::Game => Profile::Game,
        AudioTrack::Voice => Profile::Voice,
    }
}

impl Stream {
    pub(super) fn new(track: AudioTrack, source: u32) -> Result<Self, String> {
        let profile = profile_of(track);
        Ok(Self {
            track,
            source,
            channels: profile.format().channels,
            jitter: JitterBuffer::new(),
            decoder: OpusDecoder::new(profile).map_err(|err| err.to_string())?,
            pcm: [0; MAX_FRAME_SAMPLES * 2],
            pending: 0,
            pending_capture: None,
            last_packet: Instant::now(),
        })
    }

    pub(super) fn push(&mut self, packet: &Packet) {
        let header = packet.header;
        let data = &packet.data[..usize::from(packet.len)];
        if packet.redundant {
            self.jitter.push_redundant(
                header.seq,
                header.capture_us,
                header.flags,
                header.frames,
                data,
                packet.arrived,
            );
        } else {
            self.last_packet = packet.arrived;
            self.jitter.push_frames(
                header.seq,
                header.capture_us,
                header.flags,
                header.frames,
                data,
                packet.arrived,
            );
        }
    }

    pub(super) fn frame_len(&self) -> usize {
        SAMPLES_PER_CHANNEL * usize::from(self.channels)
    }

    pub(super) fn tick(&mut self, now: Instant) -> Option<(usize, Heard)> {
        let frame = self.frame_len();
        if self.pending > 0 {
            self.pending = 0;
            let capture_us = self
                .pending_capture
                .take()
                .map(|us| us.wrapping_add(10_000));
            let heard = Heard {
                capture_us,
                ..Heard::concealed(self.track)
            };
            return Some((frame, heard));
        }
        let (pcm, decoder) = (&mut self.pcm, &mut self.decoder);
        match self.jitter.pop(now) {
            Pop::Frame(packet) => {
                let samples = packet_samples(packet.data).unwrap_or(0);
                let frames = (samples / SAMPLES_PER_CHANNEL).clamp(1, 2);
                let decoded = decoder.decode_frames(Some(packet.data), frames, pcm);
                let heard = Heard {
                    track: self.track,
                    capture_us: Some(packet.capture_us),
                    arrived: Some(packet.arrived),
                };
                match decoded {
                    Ok(n) if n > frame => {
                        self.pending = n - frame;
                        self.pending_capture = Some(packet.capture_us);
                        Some((0, heard))
                    }
                    Ok(_) => Some((0, heard)),
                    Err(_) => {
                        let _ = decoder.decode(None, pcm);
                        Some((0, Heard::concealed(self.track)))
                    }
                }
            }
            Pop::Plc(lost) => {
                let lost_frames = lost.frames;
                let (next, fec, dred) = match lost.next {
                    Some((data, flags)) => (
                        Some(data),
                        flags & AudioHeader::FEC != 0,
                        flags & AudioHeader::DRED != 0,
                    ),
                    None => (None, false, false),
                };
                let recovery = decoder
                    .recover(next, fec, dred, pcm)
                    .unwrap_or(Recovery::Plc);
                if !lost.stretch {
                    self.jitter.note_recovery(recovery);
                }
                if lost_frames >= 2 && decoder.decode(None, &mut pcm[frame..]).is_ok() {
                    self.pending = frame;
                    self.pending_capture = None;
                }
                Some((0, Heard::concealed(self.track)))
            }
            Pop::Wait => None,
        }
    }
}
