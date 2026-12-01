use super::{InputCryptoError, REPLAY_WINDOW};

#[derive(Debug, Clone, Default)]
pub(super) struct ReplayWindow {
    highest: Option<u64>,
    seen: [u64; (REPLAY_WINDOW / 64) as usize],
}

impl ReplayWindow {
    pub(super) fn check(&self, seq: u64) -> Result<(), InputCryptoError> {
        let Some(highest) = self.highest else {
            return Ok(());
        };
        if seq > highest {
            return Ok(());
        }
        let age = highest - seq;
        if age >= REPLAY_WINDOW {
            return Err(InputCryptoError::TooOld(seq));
        }
        if self.seen[(age / 64) as usize] & (1 << (age % 64)) != 0 {
            return Err(InputCryptoError::Replayed(seq));
        }
        Ok(())
    }

    pub(super) fn mark(&mut self, seq: u64) {
        let Some(highest) = self.highest else {
            self.highest = Some(seq);
            self.seen = Default::default();
            self.seen[0] = 1;
            return;
        };
        if seq > highest {
            self.shift(seq - highest);
            self.highest = Some(seq);
            self.seen[0] |= 1;
        } else {
            let age = highest - seq;
            if age < REPLAY_WINDOW {
                self.seen[(age / 64) as usize] |= 1 << (age % 64);
            }
        }
    }

    fn shift(&mut self, shift: u64) {
        if shift >= REPLAY_WINDOW {
            self.seen = Default::default();
            return;
        }
        let words = (shift / 64) as usize;
        let bits = (shift % 64) as u32;
        for i in (0..self.seen.len()).rev() {
            let source = i.checked_sub(words);
            let mut value = source.map_or(0, |s| self.seen[s] << bits);
            if bits > 0
                && let Some(lower) = source.and_then(|s| s.checked_sub(1))
            {
                value |= self.seen[lower] >> (64 - bits);
            }
            self.seen[i] = value;
        }
    }
}

#[cfg(test)]
mod tests;
