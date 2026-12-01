use std::sync::Arc;

use coroom_transport::connect::{Connector, ExtraCandidates};
use coroom_transport::{Path, PublicKey};
use tracing::debug;

use super::attach::attach;
use super::ctx::HostCtx;
use crate::GuestId;
use crate::remote::SessionWarning;
use crate::remote::{REPLY_TIMEOUT, SessionEvent, lock};

pub(super) async fn connect_guest(
    ctx: Arc<HostCtx>,
    guest: GuestId,
    key: PublicKey,
    addrs: Vec<std::net::SocketAddr>,
    extra: ExtraCandidates,
) {
    let relay = ctx.relay_addr(guest);
    let (addrs, extra) = if ctx.config.force_relay {
        (Vec::new(), None)
    } else {
        (addrs, Some(extra))
    };
    let connector = Connector::new(ctx.endpoint.clone()).with_timeout(ctx.config.punch_timeout);
    let attempt = connector.try_direct_with(key, &addrs, relay, extra).await;
    let relayed = attempt
        .connection
        .as_ref()
        .is_none_or(|connection| connection.path() == Path::Relayed);
    let relay_reason = relayed.then(|| {
        if ctx.config.force_relay {
            "relay use was requested".to_owned()
        } else {
            attempt.relay_reason()
        }
    });
    if let Some(status) = lock(&ctx.core.guests).get_mut(&guest) {
        status.candidates = attempt.candidates.clone();
    }
    ctx.core.emit(SessionEvent::Candidates {
        guest: Some(guest),
        candidates: attempt.candidates,
        relay_reason: relay_reason.clone(),
    });
    let Some(connection) = attempt.connection else {
        let relay = lock(&ctx.relay_info).is_some();
        ctx.core.warn(SessionWarning::GuestUnreachable {
            who: ctx.core.guest_name(guest),
            relay,
        });
        return;
    };
    if relayed {
        debug!(guest = guest.0, reason = ?relay_reason, "no direct connection; using the relay");
    }
    if lock(&ctx.links).contains(guest) || !ctx.is_member(guest) {
        connection.close("duplicate connection");
        return;
    }
    match tokio::time::timeout(REPLY_TIMEOUT, connection.accept_control(ctx.hello.clone())).await {
        Ok(Ok(control)) if control.peer_hello().identity_pk == key => {
            attach(&ctx, guest, connection, control);
        }
        other => {
            let reason = match other {
                Ok(Ok(_)) => "the control stream is not the guest's".to_owned(),
                Ok(Err(err)) => err.to_string(),
                Err(_) => "the guest did not open the control stream in time".to_owned(),
            };
            ctx.core.warn_with(
                SessionWarning::GuestConnectFailed {
                    who: ctx.core.guest_name(guest),
                },
                reason,
            );
            connection.close("control");
        }
    }
}
