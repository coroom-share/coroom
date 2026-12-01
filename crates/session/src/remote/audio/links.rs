use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use coroom_audio::DeviceCounters;
use coroom_audio::jitter::JitterStats;
use coroom_audio::sync::{AvSync, VIDEO_WINDOW};
use crossbeam_channel::{Receiver, Sender, bounded};

use super::MAX_VOICES;
use super::stream::Stream;
use crate::latency::{AudioCounters, AudioTimeline, AudioTrack, LatencyLedger};

const HEARD_QUEUE: usize = 512;
const SPARE_VOICES: usize = 2;

#[derive(Debug, Default)]
pub(super) struct DeviceStats {
    underruns: AtomicU64,
    overruns: AtomicU64,
}

impl DeviceStats {
    pub(super) fn store(&self, counters: DeviceCounters) {
        self.underruns.store(counters.underruns, Ordering::Relaxed);
        self.overruns.store(counters.overruns, Ordering::Relaxed);
    }

    pub(super) fn load(&self) -> DeviceCounters {
        DeviceCounters {
            underruns: self.underruns.load(Ordering::Relaxed),
            overruns: self.overruns.load(Ordering::Relaxed),
        }
    }
}

#[derive(Clone)]
pub(super) struct Snapshot {
    pub(super) streams: [(AudioTrack, JitterStats); MAX_VOICES + 1],
    pub(super) len: usize,
    pub(super) av: Option<AvSync>,
}

impl Snapshot {
    pub(super) fn streams(&self) -> impl Iterator<Item = (AudioTrack, JitterStats)> + '_ {
        self.streams[..self.len].iter().copied()
    }
}

pub(super) struct Links {
    pub(super) heard: Sender<(AudioTrack, AudioTimeline)>,
    pub(super) snapshots: Sender<Snapshot>,
    pub(super) video: Receiver<(Instant, Instant)>,
    pub(super) spare_game: Receiver<Stream>,
    pub(super) spare_voices: Receiver<Stream>,
    pub(super) retired: Sender<Stream>,
}

pub(super) struct HousekeeperLinks {
    pub(super) heard: Receiver<(AudioTrack, AudioTimeline)>,
    pub(super) snapshots: Receiver<Snapshot>,
    pub(super) video: Sender<(Instant, Instant)>,
    pub(super) spare_game: Sender<Stream>,
    pub(super) spare_voices: Sender<Stream>,
    pub(super) retired: Receiver<Stream>,
}

pub(super) fn links() -> (Links, HousekeeperLinks) {
    let (heard_tx, heard_rx) = bounded(HEARD_QUEUE);
    let (snapshots_tx, snapshots_rx) = bounded(2);
    let (video_tx, video_rx) = bounded(VIDEO_WINDOW);
    let (spare_game_tx, spare_game_rx) = bounded(1);
    let (spare_voices_tx, spare_voices_rx) = bounded(SPARE_VOICES);
    let (retired_tx, retired_rx) = bounded(MAX_VOICES + 1);
    (
        Links {
            heard: heard_tx,
            snapshots: snapshots_tx,
            video: video_rx,
            spare_game: spare_game_rx,
            spare_voices: spare_voices_rx,
            retired: retired_tx,
        },
        HousekeeperLinks {
            heard: heard_rx,
            snapshots: snapshots_rx,
            video: video_tx,
            spare_game: spare_game_tx,
            spare_voices: spare_voices_tx,
            retired: retired_rx,
        },
    )
}

pub(super) fn publish(
    ledger: &LatencyLedger,
    streams: impl Iterator<Item = (AudioTrack, JitterStats)>,
    device: DeviceCounters,
) {
    let mut totals = [AudioCounters {
        device_underruns: device.underruns,
        device_overruns: device.overruns,
        ..AudioCounters::default()
    }; 2];
    let mut seen = [false; 2];
    for (track, stats) in streams {
        let index = match track {
            AudioTrack::Game => 0,
            AudioTrack::Voice => 1,
        };
        seen[index] = true;
        let total = &mut totals[index];
        total.received += stats.received;
        total.played += stats.played;
        total.concealed += stats.concealed;
        total.recovered_fec += stats.recovered_fec;
        total.recovered_dred += stats.recovered_dred;
        total.recovered_redundant += stats.recovered_redundant;
        total.late += stats.late;
        total.underruns += stats.underruns;
        total.trimmed += stats.trimmed;
        total.stretched += stats.stretched;
        total.max_gap_frames = total.max_gap_frames.max(stats.max_gap_frames);
        total.jitter_target_ms = total.jitter_target_ms.max(stats.target_ms);
        total.jitter_p95_ms = total.jitter_p95_ms.max(stats.jitter_p95_ms);
    }
    for (track, (counters, seen)) in AudioTrack::ALL
        .into_iter()
        .zip(totals.into_iter().zip(seen))
    {
        if seen {
            ledger.set_audio_counters(track, counters);
        }
    }
}
