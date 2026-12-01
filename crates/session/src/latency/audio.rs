use std::collections::VecDeque;
use std::time::Instant;

use serde::Serialize;

use super::percentiles;

pub const AUDIO_STAGES: usize = 8;

pub(super) const AUDIO_WINDOW: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub enum AudioStage {
    Captured,
    Processed,
    Encoded,
    Encrypted,
    Sent,
    Received,
    Decoded,
    Played,
}

impl AudioStage {
    pub const ALL: [AudioStage; AUDIO_STAGES] = [
        AudioStage::Captured,
        AudioStage::Processed,
        AudioStage::Encoded,
        AudioStage::Encrypted,
        AudioStage::Sent,
        AudioStage::Received,
        AudioStage::Decoded,
        AudioStage::Played,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn label(self) -> &'static str {
        match self {
            AudioStage::Captured => "capture",
            AudioStage::Processed => "processed",
            AudioStage::Encoded => "encoded",
            AudioStage::Encrypted => "encrypted",
            AudioStage::Sent => "sent",
            AudioStage::Received => "received",
            AudioStage::Decoded => "decoded",
            AudioStage::Played => "played",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub enum AudioTrack {
    Game,
    Voice,
}

impl AudioTrack {
    pub const ALL: [AudioTrack; 2] = [AudioTrack::Game, AudioTrack::Voice];

    pub const fn label(self) -> &'static str {
        match self {
            AudioTrack::Game => "game audio",
            AudioTrack::Voice => "voice",
        }
    }

    pub(super) const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSide {
    Sender,
    Receiver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioTimeline {
    pub marks: [Option<Instant>; AUDIO_STAGES],
}

impl AudioTimeline {
    pub fn mark(&mut self, stage: AudioStage, at: Instant) {
        self.marks[stage.index()] = Some(at);
    }

    pub fn at(&self, stage: AudioStage) -> Option<Instant> {
        self.marks[stage.index()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AudioSpan {
    pub from: AudioStage,
    pub to: AudioStage,
    pub samples: usize,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
}

impl AudioSpan {
    pub(super) fn new(from: AudioStage, to: AudioStage, samples: Vec<u64>) -> Self {
        let p = percentiles(samples);
        AudioSpan {
            from,
            to,
            samples: p.samples,
            p50_us: p.p50_us,
            p95_us: p.p95_us,
            p99_us: p.p99_us,
            max_us: p.max_us,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct AudioCounters {
    pub received: u64,
    pub played: u64,
    pub concealed: u64,
    pub recovered_fec: u64,
    pub recovered_dred: u64,
    pub recovered_redundant: u64,
    pub late: u64,
    pub underruns: u64,
    pub trimmed: u64,
    pub stretched: u64,
    pub max_gap_frames: u32,
    pub jitter_target_ms: f64,
    pub jitter_p95_ms: f64,
    pub sent: u64,
    pub device_underruns: u64,
    pub device_overruns: u64,
}

impl AudioCounters {
    pub fn loss_percent(&self) -> f64 {
        let expected = self.played + self.concealed;
        if expected == 0 {
            0.0
        } else {
            self.concealed as f64 * 100.0 / expected as f64
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AudioTrackSummary {
    pub track: AudioTrack,
    pub spans: Vec<AudioSpan>,
    pub total: AudioSpan,
    pub counters: AudioCounters,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct AvSummary {
    pub samples: usize,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub offset_ms: f64,
    pub adjust_ms: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AudioSummary {
    pub tracks: Vec<AudioTrackSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub av: Option<AvSummary>,
    pub speaking: Vec<String>,
    pub status: String,
}

impl AudioSummary {
    pub fn track(&self, track: AudioTrack) -> Option<&AudioTrackSummary> {
        self.tracks.iter().find(|summary| summary.track == track)
    }
}

#[derive(Debug, Default)]
pub(super) struct AudioInner {
    pub(super) timelines: [[VecDeque<AudioTimeline>; 2]; 2],
    pub(super) counters: [AudioCounters; 2],
    pub(super) av: Option<AvSummary>,
    pub(super) speaking: Vec<String>,
    pub(super) status: String,
}
