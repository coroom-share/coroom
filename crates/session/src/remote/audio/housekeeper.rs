use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;

use super::super::Core;
use super::links::{DeviceStats, HousekeeperLinks, Snapshot, publish};
use super::playout::Playout;
use super::stream::Stream;
use super::{AudioControl, talker_label};
use crate::latency::{AudioSide, AudioTrack, AvSummary};
use crate::remote::SessionWarning;

const STATUS_PERIOD: Duration = Duration::from_millis(500);

pub(super) struct Housekeeper {
    pub(super) core: Arc<Core>,
    pub(super) control: AudioControl,
    pub(super) links: HousekeeperLinks,
    pub(super) av_sync: bool,
    pub(super) last_video: u64,
    pub(super) last_status: Option<Instant>,
    pub(super) device: Arc<DeviceStats>,
}

impl Housekeeper {
    pub(super) fn tick(&mut self) {
        let ledger = &self.core.ledger;
        self.refill();
        while let Ok(stream) = self.links.retired.try_recv() {
            drop(stream);
        }
        if self.av_sync {
            let video = &self.links.video;
            ledger.video_pairs_since(&mut self.last_video, |captured, presented| {
                let _ = video.try_send((captured, presented));
            });
        }
        while let Ok((track, timeline)) = self.links.heard.try_recv() {
            ledger.record_audio(track, AudioSide::Receiver, timeline);
        }
        while let Ok(snapshot) = self.links.snapshots.try_recv() {
            self.publish(&snapshot);
        }
        let now = Instant::now();
        if self
            .last_status
            .is_none_or(|last| now.saturating_duration_since(last) >= STATUS_PERIOD)
        {
            self.last_status = Some(now);
            let speaking = self
                .control
                .talkers()
                .into_iter()
                .map(talker_label)
                .collect();
            ledger.set_voice_status(speaking, self.control.status_label());
        }
    }

    pub(super) fn refill(&self) {
        let fill = |track: AudioTrack, spares: &Sender<Stream>| {
            while !spares.is_full() {
                match Stream::new(track, 0) {
                    Ok(stream) => {
                        if spares.try_send(stream).is_err() {
                            break;
                        }
                    }
                    Err(err) => {
                        self.core.warn_with(SessionWarning::AudioFailed, err);
                        break;
                    }
                }
            }
        };
        fill(AudioTrack::Game, &self.links.spare_game);
        fill(AudioTrack::Voice, &self.links.spare_voices);
    }

    fn publish(&self, snapshot: &Snapshot) {
        let ledger = &self.core.ledger;
        if let Some(av) = &snapshot.av {
            let stats = av.stats();
            ledger.set_av(AvSummary {
                samples: stats.samples,
                p50_ms: stats.p50_abs_ms,
                p95_ms: stats.p95_abs_ms,
                offset_ms: stats.offset_ms,
                adjust_ms: stats.adjust_ms,
            });
        }
        publish(ledger, snapshot.streams(), self.device.load());
    }

    pub(super) fn finish(&mut self, playout: &Playout) {
        self.tick();
        self.publish(&playout.snapshot());
    }
}
