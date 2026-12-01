use std::sync::PoisonError;
use std::time::Instant;

use super::AppMixSource;
use super::taps::pace;
use crate::platform::ring::SILENCE_AFTER;
use crate::{AudioError, Captured, FRAME_DURATION};

impl AppMixSource {
    pub(super) fn mix_next(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        if self.scanner.is_none() {
            return Err(AudioError::Stopped);
        }
        let now = Instant::now();
        let tick = match self.next_tick {
            Some(tick) if now.saturating_duration_since(tick) < FRAME_DURATION * 5 => tick,
            _ => now,
        };
        let deadline = match self.last_audio {
            Some(at) if at + SILENCE_AFTER > tick => at + SILENCE_AFTER,
            _ => tick,
        };
        let format = self.format;
        loop {
            let seen = self.arrivals.generation();
            let ready = pace(
                &self.taps.lock().unwrap_or_else(PoisonError::into_inner),
                &mut self.lead,
                format,
            );
            if ready || Instant::now() >= deadline {
                break;
            }
            self.arrivals.wait(seen, deadline);
        }
        let needed = format.samples_per_frame();
        self.mixer.begin();
        let mut captured_at: Option<Instant> = None;
        {
            let taps = self.taps.lock().unwrap_or_else(PoisonError::into_inner);
            for (index, tap) in taps.values().enumerate() {
                if let Some(at) = tap.shared.try_take(format, &mut self.scratch) {
                    captured_at = Some(captured_at.map_or(at, |earliest| earliest.min(at)));
                    self.mixer.add(
                        u32::try_from(index).unwrap_or(u32::MAX),
                        &self.scratch,
                        format.channels,
                    );
                }
            }
        }
        out.clear();
        out.resize(needed, 0);
        if self.mixer.added() > 0 {
            self.mixer.finish(out);
            let mixed = Instant::now();
            self.last_audio = Some(mixed);
            self.next_tick = Some(mixed + FRAME_DURATION);
        } else {
            self.next_tick = Some(deadline + FRAME_DURATION);
        }
        Ok(Captured {
            samples: needed,
            captured_at: captured_at.unwrap_or(deadline),
            channels: format.channels,
        })
    }
}
