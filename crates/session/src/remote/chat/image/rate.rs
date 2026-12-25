use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use super::{CHAT_IMAGE_RATE, CHAT_IMAGE_RATE_BYTES, CHAT_IMAGE_RATE_WINDOW, ImageId};

#[derive(Debug, Default)]
pub(crate) struct ImageRate {
    sent: VecDeque<(Instant, usize)>,
    leaving: BTreeMap<ImageId, usize>,
}

fn fits(count: usize, total: usize, bytes: usize) -> bool {
    count < CHAT_IMAGE_RATE && total + bytes <= CHAT_IMAGE_RATE_BYTES
}

impl ImageRate {
    fn expire(&mut self, now: Instant) {
        self.sent
            .retain(|(at, _)| *at + CHAT_IMAGE_RATE_WINDOW > now);
    }

    pub(crate) fn check(&mut self, now: Instant, bytes: usize) -> Result<(), Duration> {
        self.expire(now);
        let leaving = self.leaving.values().map(|bytes| (now, *bytes));
        let counted: Vec<(Instant, usize)> = self.sent.iter().copied().chain(leaving).collect();
        let mut total: usize = counted.iter().map(|(_, bytes)| bytes).sum();
        let mut count = counted.len();
        if fits(count, total, bytes) {
            return Ok(());
        }
        let mut free_at = now;
        for (at, size) in &counted {
            free_at = *at + CHAT_IMAGE_RATE_WINDOW;
            total -= size;
            count -= 1;
            if fits(count, total, bytes) {
                break;
            }
        }
        Err(free_at.saturating_duration_since(now))
    }

    pub(crate) fn try_record(&mut self, now: Instant, bytes: usize) -> Result<(), Duration> {
        self.check(now, bytes)?;
        self.sent.push_back((now, bytes));
        Ok(())
    }

    pub(crate) fn try_hold(
        &mut self,
        now: Instant,
        id: ImageId,
        bytes: usize,
    ) -> Result<(), Duration> {
        self.check(now, bytes)?;
        self.leaving.insert(id, bytes);
        Ok(())
    }

    pub(crate) fn settle(&mut self, now: Instant, id: &ImageId) {
        if let Some(bytes) = self.leaving.remove(id) {
            self.sent.push_back((now, bytes));
        }
    }

    pub(crate) fn release(&mut self, id: &ImageId) {
        self.leaving.remove(id);
    }

    pub(crate) fn is_idle(&mut self, now: Instant) -> bool {
        self.expire(now);
        self.sent.is_empty() && self.leaving.is_empty()
    }
}
