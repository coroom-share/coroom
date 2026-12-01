use std::time::{Duration, Instant};

use coroom_audio::jitter::JitterStats;

use super::links::Snapshot;
use super::playout::Playout;
use super::{IDLE_SOURCE, MAX_VOICES, PUBLISH_TICKS, SYNC_TICKS};
use crate::latency::{AudioStage, AudioTimeline, AudioTrack};

impl Playout {
    fn local_capture(&mut self, capture_us: u32) -> Option<Instant> {
        let stale = self
            .anchor
            .is_none_or(|(_, _, at_tick)| self.ticks.wrapping_sub(at_tick) >= SYNC_TICKS);
        if stale {
            let anchored = (self.to_local)(capture_us)?;
            self.anchor = Some((capture_us, anchored, self.ticks));
            return Some(anchored);
        }
        let (anchor_us, anchored, _) = self.anchor?;
        let delta = capture_us.wrapping_sub(anchor_us) as i32;
        let offset = Duration::from_micros(u64::from(delta.unsigned_abs()));
        if delta >= 0 {
            anchored.checked_add(offset)
        } else {
            anchored.checked_sub(offset)
        }
    }

    pub(super) fn played(&mut self, out: &[i16], decided: Instant, played_at: Instant) {
        if let Some(render) = &mut self.render {
            render.feed_render(out, self.channels);
        }
        for index in 0..self.heard.len() {
            let info = self.heard[index];
            let Some(capture) = info.capture_us.and_then(|us| self.local_capture(us)) else {
                continue;
            };
            let mut timeline = AudioTimeline::default();
            timeline.mark(AudioStage::Captured, capture);
            if let Some(arrived) = info.arrived {
                timeline.mark(AudioStage::Received, arrived);
            }
            timeline.mark(AudioStage::Decoded, decided);
            timeline.mark(AudioStage::Played, played_at);
            let _ = self.links.heard.try_send((info.track, timeline));
            if info.track == AudioTrack::Game
                && let Some(av) = &mut self.av
            {
                av.on_audio(capture, played_at);
            }
        }
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(SYNC_TICKS)
            && let Some(av) = &mut self.av
        {
            while let Ok((captured, presented)) = self.links.video.try_recv() {
                av.on_video(captured, presented);
            }
            if let Some(stream) = &mut self.game {
                let (min, max) = stream.jitter.extra_delay_range_ms();
                av.set_limits(min, max);
                stream.jitter.set_extra_delay(av.recommend());
            }
        }
        if self.ticks.is_multiple_of(PUBLISH_TICKS) {
            let _ = self.links.snapshots.try_send(self.snapshot());
            self.retire_idle(decided);
        }
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        let mut snapshot = Snapshot {
            streams: [(AudioTrack::Game, JitterStats::default()); MAX_VOICES + 1],
            len: 0,
            av: self.av.clone(),
        };
        for stream in self.game.iter().chain(self.voices.iter()) {
            if snapshot.len < snapshot.streams.len() {
                snapshot.streams[snapshot.len] = (stream.track, stream.jitter.stats());
                snapshot.len += 1;
            }
        }
        snapshot
    }

    fn retire_idle(&mut self, now: Instant) {
        let mut index = 0;
        while index < self.voices.len() {
            if now.saturating_duration_since(self.voices[index].last_packet) < IDLE_SOURCE {
                index += 1;
                continue;
            }
            let stream = self.voices.swap_remove(index);
            if let Err(err) = self.links.retired.try_send(stream) {
                self.voices.push(err.into_inner());
                index += 1;
            }
        }
    }
}
