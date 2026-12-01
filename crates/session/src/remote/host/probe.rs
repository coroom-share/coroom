use std::sync::Arc;
use std::sync::atomic::Ordering;

use coroom_transport::media::{
    CHECK_PROBE_PACKETS, MediaSender, PROBE_POLL, PROBE_SPACING, startup_probe_paces,
};
use coroom_transport::relay::BindingState;
use tracing::debug;

use super::ctx::HostCtx;
use crate::GuestId;
use crate::remote::lock;

pub(super) async fn probe_link(ctx: Arc<HostCtx>, guest: GuestId, sender: Arc<MediaSender>) {
    let paces = startup_probe_paces(ctx.max_kbps.load(Ordering::Acquire));
    for (train, pace) in paces.into_iter().enumerate() {
        if train > 0 {
            tokio::time::sleep(PROBE_SPACING).await;
        }
        if lock(&ctx.links).misses_video(guest) {
            break;
        }
        if let Err(err) = sender.send_probe(pace).await {
            debug!(error = %err, "could not send the link probe");
            return;
        }
    }
    let closed = sender.connection().clone();
    let periodic = async {
        loop {
            tokio::time::sleep(PROBE_POLL).await;
            if ctx.core.ended() {
                return;
            }
            if lock(&ctx.links).misses_video(guest) {
                continue;
            }
            if let Some(pace) = sender.probe_due() {
                debug!(kbps = pace, "periodic link probe");
                if let Err(err) = sender.send_probe_train(pace, CHECK_PROBE_PACKETS).await {
                    debug!(error = %err, "periodic probe not sent");
                    return;
                }
            }
        }
    };
    tokio::select! {
        () = periodic => {}
        _ = closed.closed() => {}
    }
}

pub(super) async fn watch_relay(
    ctx: std::sync::Weak<HostCtx>,
    mut state: tokio::sync::watch::Receiver<BindingState>,
) {
    while state.changed().await.is_ok() {
        let BindingState::Lost(code) = *state.borrow_and_update() else {
            continue;
        };
        if let Some(ctx) = ctx.upgrade() {
            ctx.relay_unavailable(crate::remote::RelayProblem::Stopped(format!("{code:?}")));
        }
        return;
    }
}
