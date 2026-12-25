use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::{CHAT_IMAGE_RATE, CHAT_IMAGE_RATE_BYTES, CHAT_IMAGE_RATE_WINDOW};

#[derive(Debug, Default)]
pub(crate) struct ImageRate {
    sent: VecDeque<(Instant, usize)>,
}

impl ImageRate {
    fn expire(&mut self, now: Instant) {
        self.sent
            .retain(|(at, _)| *at + CHAT_IMAGE_RATE_WINDOW > now);
    }

    pub(crate) fn check(&mut self, now: Instant, bytes: usize) -> Result<(), Duration> {
        self.expire(now);
        let mut total: usize = self.sent.iter().map(|(_, bytes)| bytes).sum();
        let mut count = self.sent.len();
        if count < CHAT_IMAGE_RATE && total + bytes <= CHAT_IMAGE_RATE_BYTES {
            return Ok(());
        }
        let mut free_at = now;
        for (at, size) in &self.sent {
            free_at = *at + CHAT_IMAGE_RATE_WINDOW;
            total -= size;
            count -= 1;
            if count < CHAT_IMAGE_RATE && total + bytes <= CHAT_IMAGE_RATE_BYTES {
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
}
