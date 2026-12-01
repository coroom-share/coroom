use std::time::{Duration, Instant};

use coroom_audio::sync::RECOMMEND_PERIOD;
use coroom_transport::proto::audio::{AudioHeader, MAX_REDUNDANT, split_redundant};
use coroom_transport::proto::media::Track;
use crossbeam_channel::{Receiver, Sender};
use tracing::debug;

use super::{Core, SessionEvent};
use crate::latency::AudioTrack;

mod capture;
mod config;
mod control;
mod error;
mod fallback;
mod housekeeper;
mod links;
mod marks;
mod output;
mod play;
mod playout;
mod reader;
mod redundancy;
mod sealer;
mod slots;
mod stream;
mod switch;
#[cfg(test)]
mod tests;
mod voice;

pub(crate) use capture::game_capture_loop;
pub use config::{GuestAudio, HostAudio, TalkMode, VoiceInput};
pub use control::{AudioControl, talker_label};
pub use error::{AudioIssue, DeviceSwitchError};
pub(crate) use play::{Player, play_loop};
pub(crate) use reader::AudioReader;
pub(crate) use voice::voice_capture_loop;

pub const MAX_PACKET: usize = coroom_audio::jitter::MAX_PACKET;
pub const MAX_VOICE_GAIN: f32 = 2.0;
pub const DEFAULT_GAME_BITRATE: u32 = 128_000;
pub const DEFAULT_VOICE_BITRATE: u32 = 32_000;

const PACKET_QUEUE: usize = 512;
const PUBLISH_TICKS: u32 = 50;
const SYNC_TICKS: u32 =
    (RECOMMEND_PERIOD.as_millis() / coroom_audio::FRAME_DURATION.as_millis()) as u32;
const IDLE_SOURCE: Duration = Duration::from_secs(60);
const PULL_WATCH: Duration = Duration::from_millis(20);
const MAX_VOICES: usize = 16;
const GAME_SOURCE: u32 = u32::MAX;
const DEAD_DEVICE_POLL: Duration = Duration::from_millis(20);

const _: () = assert!(PUBLISH_TICKS.is_multiple_of(SYNC_TICKS));

fn report(core: &Core, issue: AudioIssue) {
    tracing::warn!(%issue, "audio problem in the room");
    core.emit(SessionEvent::Audio(issue));
}

fn realtime(thread: &str) {
    match coroom_audio::realtime::promote_current_thread() {
        Ok(via) => debug!(thread, via, "audio thread in real time"),
        Err(reason) => debug!(thread, %reason, "audio thread without real time"),
    }
}

#[derive(Clone)]
pub(crate) struct Packet {
    pub(crate) track: AudioTrack,
    pub(crate) source: u32,
    pub(crate) header: AudioHeader,
    pub(crate) arrived: Instant,
    pub(crate) redundant: bool,
    pub(crate) len: u16,
    pub(crate) data: [u8; MAX_PACKET],
}

impl Packet {
    pub(crate) fn parse(
        track: AudioTrack,
        source: u32,
        plain: &[u8],
        arrived: Instant,
    ) -> Option<Packet> {
        Self::parse_all(track, source, plain, arrived)
            .into_iter()
            .next()
            .flatten()
    }

    pub(crate) fn parse_all(
        track: AudioTrack,
        source: u32,
        plain: &[u8],
        arrived: Instant,
    ) -> [Option<Packet>; 1 + MAX_REDUNDANT] {
        let mut out = [None, None, None];
        let Ok((header, body)) = AudioHeader::parse(plain) else {
            return out;
        };
        let Ok(((blocks, count), primary)) = split_redundant(header.flags, body) else {
            return out;
        };
        let packet_us = u32::from(header.frames) * coroom_audio::FRAME_DURATION.as_micros() as u32;
        let packet = |back: u32, opus: &[u8]| {
            if opus.is_empty() || opus.len() > MAX_PACKET {
                return None;
            }
            let mut data = [0u8; MAX_PACKET];
            data[..opus.len()].copy_from_slice(opus);
            let shift = Duration::from_micros(u64::from(back * packet_us));
            Some(Packet {
                track,
                source,
                header: AudioHeader {
                    seq: header.seq.wrapping_sub(back),
                    capture_us: header.capture_us.wrapping_sub(back * packet_us),
                    flags: header.flags & !AudioHeader::REDUNDANT,
                    ..header
                },
                arrived: arrived.checked_sub(shift).unwrap_or(arrived),
                redundant: back > 0,
                len: opus.len() as u16,
                data,
            })
        };
        out[0] = packet(0, primary);
        if out[0].is_some() {
            for (back, block) in (1..).zip(&blocks[..count]) {
                out[back as usize] = packet(back, block);
            }
        }
        out
    }
}

pub(crate) fn packet_channel() -> (Sender<Packet>, Receiver<Packet>) {
    crossbeam_channel::bounded(PACKET_QUEUE)
}

pub(crate) fn extend_us(reference: u64, low: u32) -> u64 {
    let delta = (reference as u32).wrapping_sub(low) as i32;
    (reference as i64 - i64::from(delta)).max(0) as u64
}

pub(crate) trait AudioOut: Send + Sync {
    fn send(&self, track: Track, seq: u32, sealed: &[u8]) -> bool;
    fn has_targets(&self, track: Track) -> bool;
    fn host_us(&self, at: Instant) -> Option<u64>;
    fn speaking(&self, speaking: bool);
    fn loss(&self) -> Option<f64> {
        None
    }
}
