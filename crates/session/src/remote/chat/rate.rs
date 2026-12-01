use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::{CHAT_ECHO_EXPIRY, CHAT_RATE_MESSAGES, CHAT_RATE_WINDOW};

#[derive(Debug, Clone, Copy)]
struct Slot {
    sent: Instant,
    confirmed: Option<Instant>,
}

impl Slot {
    fn expires(&self) -> Instant {
        match self.confirmed {
            Some(at) => at + CHAT_RATE_WINDOW,
            None => self.sent + CHAT_ECHO_EXPIRY,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct RateLimiter {
    slots: VecDeque<Slot>,
}

impl RateLimiter {
    fn expire(&mut self, now: Instant) {
        self.slots.retain(|slot| slot.expires() > now);
    }

    pub(crate) fn check(&mut self, now: Instant) -> Result<(), Duration> {
        self.expire(now);
        if self.slots.len() < CHAT_RATE_MESSAGES {
            return Ok(());
        }
        let first = self.slots.iter().map(Slot::expires).min().unwrap_or(now);
        Err(first.saturating_duration_since(now))
    }

    pub(crate) fn record(&mut self, now: Instant, confirmed: bool) {
        self.slots.push_back(Slot {
            sent: now,
            confirmed: confirmed.then_some(now),
        });
    }

    pub(crate) fn try_record(&mut self, now: Instant, confirmed: bool) -> Result<(), Duration> {
        self.check(now)?;
        self.record(now, confirmed);
        Ok(())
    }

    pub(crate) fn confirm(&mut self, now: Instant) {
        if let Some(slot) = self.slots.iter_mut().find(|slot| slot.confirmed.is_none()) {
            slot.confirmed = Some(now);
        }
    }
}
