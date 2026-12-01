use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_transport::connect::RelayInfo;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::signal::SignalClient;
use tokio::task::JoinHandle;

use super::ctx::HostCtx;
use super::room::Room;
use super::setup::create_room;
use crate::SessionError;
use crate::remote::{SessionEvent, Trouble, lock};

pub(super) const GIVE_UP_AFTER: Duration = Duration::from_secs(60);
pub(super) const RETRY_MAX: Duration = Duration::from_secs(15);

type Recreated = Result<(SignalClient, String, Option<RelayInfo>), SessionError>;

pub(super) struct ServerLoss {
    since: Instant,
    next_try: Instant,
    wait: Duration,
    unreachable: bool,
    attempt: Option<JoinHandle<Recreated>>,
}

impl ServerLoss {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            since: now,
            next_try: now,
            wait: Duration::from_secs(1),
            unreachable: false,
            attempt: None,
        }
    }

    pub(super) fn failed(&mut self, now: Instant) -> bool {
        self.next_try = now + self.wait;
        self.wait = (self.wait * 2).min(RETRY_MAX);
        let newly = !self.unreachable && now.saturating_duration_since(self.since) >= GIVE_UP_AFTER;
        self.unreachable |= newly;
        newly
    }

    pub(super) fn due(&self, now: Instant) -> bool {
        self.attempt.is_none() && now >= self.next_try
    }
}

pub(super) fn lost(ctx: &HostCtx, why: &str) -> ServerLoss {
    tracing::warn!(
        reason = why,
        "the server connection was lost; the room keeps running"
    );
    ctx.core.trouble(Trouble::ServerLost, true);
    ServerLoss::new(Instant::now())
}

pub(super) async fn retry(
    loss: &mut ServerLoss,
    room: &mut Room,
    signal: &mut SignalClient,
) -> bool {
    let now = Instant::now();
    if loss.due(now) {
        let ctx = Arc::clone(&room.ctx);
        loss.attempt = Some(tokio::spawn(async move {
            create_room(&ctx.core, &ctx.config, &ctx.endpoint).await
        }));
        return false;
    }
    let Some(attempt) = loss.attempt.take_if(|attempt| attempt.is_finished()) else {
        return false;
    };
    match attempt.await {
        Ok(Ok((client, code, _relay))) => {
            *signal = client;
            recovered(room, signal, code, loss.unreachable);
            true
        }
        Ok(Err(err)) => {
            tracing::info!(error = %err, "the server is still unreachable");
            if loss.failed(now) {
                room.ctx.core.trouble(Trouble::ServerUnreachable, true);
            }
            false
        }
        Err(err) => {
            tracing::warn!(error = %err, "the reconnection task failed");
            loss.failed(now);
            false
        }
    }
}

fn recovered(room: &mut Room, signal: &SignalClient, code: String, unreachable: bool) {
    let ctx = Arc::clone(&room.ctx);
    ctx.signal.adopt(&signal.sender());
    tracing::info!("the server is back; the room has a new code");
    room.code = code.clone();
    *lock(&ctx.core.room_code) = Some(code.clone());
    if !room.members.is_empty() {
        ctx.broadcast(&ControlMessage::MoveToRoom {
            code: code.clone(),
            host_name: ctx.config.room_name.clone(),
        });
    }
    ctx.core.emit(SessionEvent::RoomCreated {
        code,
        fingerprint: ctx.core.identity.fingerprint(),
    });
    if unreachable {
        ctx.core.trouble(Trouble::ServerUnreachable, false);
    }
    ctx.core.trouble(Trouble::ServerLost, false);
}

#[cfg(test)]
mod tests;
