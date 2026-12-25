use super::*;

pub const FRAMES_AHEAD: usize = 2;

#[derive(Debug, Clone)]
pub struct Shot {
    pub still: Still,
    pub delay: Duration,
}

#[derive(Debug, Clone)]
pub struct Frames {
    pub shots: Receiver<Shot>,
    pub awaited: Arc<AtomicBool>,
}

impl Frames {
    fn take(&self) -> Result<Shot, TryRecvError> {
        match self.shots.try_recv() {
            Err(TryRecvError::Empty) => {
                self.awaited.store(true, Ordering::SeqCst);
                self.shots.try_recv()
            }
            shot => shot,
        }
    }
}

#[derive(Debug)]
pub struct Strip {
    frames: Frames,
    pub(super) frame: Option<Still>,
    pub(super) next: Option<Shot>,
    pub(super) uploading: bool,
    until: Instant,
}

impl Strip {
    pub(super) fn new(frames: Frames, now: Instant) -> Self {
        Self {
            frames,
            frame: None,
            next: None,
            uploading: false,
            until: now,
        }
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        let waits = match self.next {
            Some(_) => self.uploading,
            None => self.frames.shots.is_empty(),
        };
        (!waits).then_some(self.until)
    }

    fn pull(&mut self) -> Result<Option<Still>, TryRecvError> {
        if self.next.is_some() {
            return Ok(None);
        }
        let shot = match self.frames.take() {
            Err(TryRecvError::Empty) => return Ok(None),
            shot => shot?,
        };
        self.uploading = shot.still.bytes() >= UPLOAD_AT_ONCE;
        let upload = self.uploading.then(|| shot.still.clone());
        self.next = Some(shot);
        Ok(upload)
    }

    fn turn(&mut self, now: Instant) {
        if self.uploading || self.until > now {
            return;
        }
        if let Some(shot) = self.next.take() {
            let late = now.duration_since(self.until) > shot.delay;
            self.until = if late { now } else { self.until } + shot.delay;
            self.frame = Some(shot.still);
        }
    }

    pub(super) fn advance(&mut self, now: Instant) -> Result<Option<Still>, TryRecvError> {
        let waited = self.pull()?;
        self.turn(now);
        Ok(waited.or(self.pull()?))
    }
}
