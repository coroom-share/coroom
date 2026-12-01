use std::collections::VecDeque;
use std::sync::{MutexGuard, PoisonError};

use super::LatencyLedger;
use crate::latency::audio::{AUDIO_WINDOW, AudioInner};
use crate::latency::{
    AudioCounters, AudioSide, AudioSpan, AudioStage, AudioSummary, AudioTimeline, AudioTrack,
    AudioTrackSummary, AvSummary, duration_us,
};

fn span(ring: &VecDeque<AudioTimeline>, from: AudioStage, to: AudioStage) -> AudioSpan {
    let samples = ring
        .iter()
        .filter_map(|timeline| {
            let (a, b) = (timeline.at(from)?, timeline.at(to)?);
            Some(duration_us(b.saturating_duration_since(a)))
        })
        .collect();
    AudioSpan::new(from, to, samples)
}

fn track_spans(
    sender: &VecDeque<AudioTimeline>,
    receiver: &VecDeque<AudioTimeline>,
) -> Vec<AudioSpan> {
    let mut spans: Vec<AudioSpan> = Vec::new();
    for ring in [sender, receiver] {
        let Some(sample) = ring.back() else {
            continue;
        };
        let marked: Vec<AudioStage> = AudioStage::ALL
            .into_iter()
            .filter(|stage| sample.at(*stage).is_some())
            .collect();
        for pair in marked.windows(2) {
            let stats = span(ring, pair[0], pair[1]);
            if stats.samples > 0 && !spans.iter().any(|s| s.from == pair[0]) {
                spans.push(stats);
            }
        }
    }
    spans.sort_by_key(|s| s.from);
    spans
}

impl LatencyLedger {
    fn audio(&self) -> MutexGuard<'_, AudioInner> {
        self.audio.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn record_audio(&self, track: AudioTrack, side: AudioSide, timeline: AudioTimeline) {
        let mut audio = self.audio();
        let ring = &mut audio.timelines[track.index()][side as usize];
        if ring.len() >= AUDIO_WINDOW {
            ring.pop_front();
        }
        ring.push_back(timeline);
    }

    pub fn set_audio_counters(&self, track: AudioTrack, counters: AudioCounters) {
        let mut audio = self.audio();
        let sent = audio.counters[track.index()].sent;
        audio.counters[track.index()] = AudioCounters { sent, ..counters };
    }

    pub fn audio_counters(&self, track: AudioTrack) -> AudioCounters {
        self.audio().counters[track.index()]
    }

    pub fn record_audio_sent(&self, track: AudioTrack, packets: u64) {
        self.audio().counters[track.index()].sent += packets;
    }

    pub fn set_av(&self, av: AvSummary) {
        self.audio().av = Some(av);
    }

    pub fn set_voice_status(&self, speaking: Vec<String>, status: String) {
        let mut audio = self.audio();
        audio.speaking = speaking;
        audio.status = status;
    }

    pub fn audio_summary(&self) -> Option<AudioSummary> {
        let audio = self.audio();
        let mut tracks = Vec::new();
        for track in AudioTrack::ALL {
            let [sender, receiver] = &audio.timelines[track.index()];
            let counters = audio.counters[track.index()];
            if sender.is_empty() && receiver.is_empty() && counters == AudioCounters::default() {
                continue;
            }
            let total = if receiver.is_empty() {
                span(sender, AudioStage::Captured, AudioStage::Sent)
            } else {
                span(receiver, AudioStage::Captured, AudioStage::Played)
            };
            tracks.push(AudioTrackSummary {
                track,
                spans: track_spans(sender, receiver),
                total,
                counters,
            });
        }
        if tracks.is_empty() && audio.av.is_none() && audio.status.is_empty() {
            return None;
        }
        Some(AudioSummary {
            tracks,
            av: audio.av,
            speaking: audio.speaking.clone(),
            status: audio.status.clone(),
        })
    }
}
