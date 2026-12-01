use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_audio::codec::{MAX_PACKET, OpusEncoder, Profile, is_silk_or_hybrid};
use coroom_audio::{AudioError, AudioSource};
use coroom_transport::crypto::sframe::FrameEncryptor;
use coroom_transport::proto::audio::{AUDIO_HEADER_LEN, AudioHeader, write_redundant};
use coroom_transport::proto::media::Track;

use super::super::Core;
use super::redundancy::History;
use crate::latency::{AudioStage, AudioTimeline};

pub(super) struct Sealer {
    encoder: OpusEncoder,
    encryptor: Option<FrameEncryptor>,
    track: Track,
    pub(super) seq: u32,
    opus: [u8; MAX_PACKET],
    history: History,
    pub(super) copies: usize,
    plain: Vec<u8>,
    sealed: Vec<u8>,
}

impl Sealer {
    pub(super) fn new(
        core: &Core,
        profile: Profile,
        track: Track,
        bitrate: u32,
    ) -> Result<Self, String> {
        let mut encoder = OpusEncoder::new(profile).map_err(|err| err.to_string())?;
        encoder
            .set_bitrate(bitrate)
            .map_err(|err| err.to_string())?;
        Ok(Self {
            encoder,
            encryptor: core
                .sframe
                .then(|| core.ring.encryptor(core.own_leaf.load(Ordering::Acquire))),
            track,
            seq: 0,
            opus: [0; MAX_PACKET],
            history: History::default(),
            copies: 0,
            plain: Vec::with_capacity(AUDIO_HEADER_LEN + MAX_PACKET),
            sealed: Vec::with_capacity(AUDIO_HEADER_LEN + MAX_PACKET + 64),
        })
    }

    pub(super) fn refresh_leaf(&mut self, core: &Core) {
        if core.sframe {
            self.encryptor = Some(core.ring.encryptor(core.own_leaf.load(Ordering::Acquire)));
        }
    }

    pub(super) fn seal(
        &mut self,
        pcm: &[i16],
        frames: u8,
        capture_us: u32,
        extra_flags: u8,
        timeline: &mut AudioTimeline,
    ) -> Result<&[u8], String> {
        let len = self
            .encoder
            .encode(pcm, &mut self.opus)
            .map_err(|err| err.to_string())?;
        timeline.mark(AudioStage::Encoded, Instant::now());
        let opus = &self.opus[..len];
        let mut flags = extra_flags;
        if self.encoder.fec() && is_silk_or_hybrid(opus) {
            flags |= AudioHeader::FEC;
        }
        if self.encoder.dred() {
            flags |= AudioHeader::DRED;
        }
        let blocks = self.history.blocks(self.copies, len);
        if !blocks.is_empty() {
            flags |= AudioHeader::REDUNDANT;
        }
        let header = AudioHeader {
            seq: self.seq,
            capture_us,
            frames,
            flags,
        };
        self.plain.clear();
        self.plain.extend_from_slice(&header.to_bytes());
        write_redundant(&blocks, &mut self.plain);
        self.plain.extend_from_slice(opus);
        if self.copies > 0 {
            self.history.push(opus);
        } else {
            self.history.clear();
        }
        self.seq = self.seq.wrapping_add(1);
        let sealed: &[u8] = match &mut self.encryptor {
            Some(encryptor) => {
                encryptor
                    .encrypt_into(self.track as u8, &self.plain, &mut self.sealed)
                    .map_err(|err| err.to_string())?;
                &self.sealed
            }
            None => &self.plain,
        };
        timeline.mark(AudioStage::Encrypted, Instant::now());
        Ok(sealed)
    }
}

pub(super) fn frames_of(frame_ms: u8) -> u8 {
    if frame_ms >= 20 { 2 } else { 1 }
}

pub(super) fn read_packet(
    source: &mut dyn AudioSource,
    frames: u8,
    frame: &mut Vec<i16>,
    pcm: &mut Vec<i16>,
) -> Result<Instant, AudioError> {
    pcm.clear();
    let mut first = None;
    for _ in 0..frames {
        let captured = source.read(frame)?;
        first.get_or_insert(captured.captured_at);
        pcm.extend_from_slice(&frame[..captured.samples]);
    }
    Ok(first.unwrap_or_else(Instant::now))
}
