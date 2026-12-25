use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use coroom_session::codec::picture::{Frame, PictureError, Player, decode};

use super::pixels::premultiply;

struct Reel {
    ahead: Option<Frame>,
    player: Option<Player>,
}

impl Reel {
    fn next_into(&mut self, target: &mut [u8]) -> Option<Duration> {
        let frame = match (self.ahead.take(), &mut self.player) {
            (Some(frame), _) => frame,
            (None, Some(player)) => player.next_frame().ok()?,
            (None, None) => return None,
        };
        premultiply(&frame.pixels.rgba, target).then_some(frame.delay)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    pub handle: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Default)]
pub struct Reels {
    last: AtomicU64,
    open: Mutex<HashMap<u64, Arc<Mutex<Reel>>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Reels {
    pub fn still(&self, bytes: &[u8], max_side: u32) -> Result<Opened, PictureError> {
        let pixels = decode(bytes, Some(max_side))?;
        let first = Frame {
            pixels,
            delay: Duration::ZERO,
        };
        Ok(self.keep(first, None))
    }

    pub fn moving(&self, bytes: Arc<Vec<u8>>, max_side: u32) -> Result<Opened, PictureError> {
        let mut player = Player::open(bytes, Some(max_side))?;
        let first = player.next_frame()?;
        Ok(self.keep(first, Some(player)))
    }

    pub(super) fn keep(&self, first: Frame, player: Option<Player>) -> Opened {
        let opened = Opened {
            handle: self.last.fetch_add(1, Ordering::AcqRel) + 1,
            width: first.pixels.width,
            height: first.pixels.height,
        };
        let reel = Reel {
            ahead: Some(first),
            player,
        };
        lock(&self.open).insert(opened.handle, Arc::new(Mutex::new(reel)));
        opened
    }

    pub fn next_into(&self, handle: u64, target: &mut [u8]) -> Option<Duration> {
        let reel = lock(&self.open).get(&handle).cloned()?;
        lock(&reel).next_into(target)
    }

    pub fn close(&self, handle: u64) {
        lock(&self.open).remove(&handle);
    }
}
