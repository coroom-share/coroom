use std::sync::Arc;
use std::time::{Duration, Instant};

use super::codec::renegotiate;
use super::ctx::HostCtx;
use crate::remote::{Trouble, lock};

pub(super) const RESTART_WINDOW: Duration = Duration::from_secs(60);
pub(super) const RESTARTS_BEFORE_GIVING_UP: usize = 3;

#[derive(Debug, Default)]
pub(super) struct EncoderTrouble {
    failures: Vec<Instant>,
    failed: bool,
}

impl EncoderTrouble {
    pub(super) fn fail(&mut self, now: Instant) -> bool {
        self.failures
            .retain(|at| now.saturating_duration_since(*at) < RESTART_WINDOW);
        self.failures.push(now);
        self.failed = self.failures.len() > RESTARTS_BEFORE_GIVING_UP;
        self.failed
    }

    pub(super) fn give_up(&mut self) {
        self.failed = true;
    }

    pub(super) fn recover(&mut self) -> bool {
        if !self.failed {
            return false;
        }
        self.failed = false;
        self.failures.clear();
        true
    }
}

pub(super) async fn restart_encoder(ctx: Arc<HostCtx>, why: String) {
    tracing::warn!(error = %why, "the video encoder stopped");
    if lock(&ctx.encoder_trouble).fail(Instant::now()) {
        ctx.core.trouble(Trouble::EncoderFailed, true);
        return;
    }
    ctx.core.trouble(Trouble::EncoderStopped, true);
    *ctx.current.lock().await = None;
    renegotiate(&ctx, None).await;
    if ctx.current.lock().await.is_some() {
        ctx.core.trouble(Trouble::EncoderStopped, false);
    } else {
        lock(&ctx.encoder_trouble).give_up();
        ctx.core.trouble(Trouble::EncoderFailed, true);
    }
}

pub(super) fn encoder_opened(ctx: &HostCtx) {
    if lock(&ctx.encoder_trouble).recover() {
        ctx.core.trouble(Trouble::EncoderFailed, false);
        ctx.core.trouble(Trouble::EncoderStopped, false);
    }
}

#[cfg(test)]
mod tests;
