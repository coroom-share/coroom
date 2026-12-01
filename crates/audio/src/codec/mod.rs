use opusic_c::{Channels, ErrorCode, SampleRate};

use crate::{AudioError, AudioFormat};

mod decoder;
mod encoder;

pub use decoder::OpusDecoder;
pub use encoder::OpusEncoder;

pub const MAX_PACKET: usize = 1275;

pub const DRED_FRAMES: u8 = 10;

pub const VOICE_EXPECTED_LOSS: u8 = 10;

fn codec_error(what: &str) -> impl Fn(ErrorCode) -> AudioError + '_ {
    move |code| AudioError::Codec(format!("{what}: {code:?}"))
}

pub fn libopus_version() -> &'static str {
    let full = opusic_c::version();
    full.strip_prefix("libopus ").unwrap_or(full)
}

pub const fn dred_available() -> bool {
    crate::platform::dred::AVAILABLE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Profile {
    Game,
    Voice,
}

impl Profile {
    pub const fn format(self) -> AudioFormat {
        match self {
            Profile::Game => AudioFormat::GAME,
            Profile::Voice => AudioFormat::VOICE,
        }
    }

    pub const fn default_bitrate(self) -> u32 {
        match self {
            Profile::Game => 128_000,
            Profile::Voice => 32_000,
        }
    }

    pub const fn bitrate_range(self) -> (u32, u32) {
        match self {
            Profile::Game => (128_000, 160_000),
            Profile::Voice => (32_000, 48_000),
        }
    }

    const fn channels(self) -> Channels {
        match self {
            Profile::Game => Channels::Stereo,
            Profile::Voice => Channels::Mono,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Recovery {
    Fec,
    Dred,
    Plc,
}

pub fn packet_samples(packet: &[u8]) -> Option<usize> {
    opusic_c::utils::get_nb_samples(packet, SampleRate::Hz48000).ok()
}

pub fn is_silk_or_hybrid(packet: &[u8]) -> bool {
    packet.first().is_some_and(|toc| (toc >> 3) < 16)
}

pub const fn is_dtx_packet(len: usize) -> bool {
    len <= 2
}
