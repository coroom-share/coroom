use std::net::SocketAddr;

use tokio::sync::{mpsc, watch};
use tracing::{debug, warn};

use coroom_proto::PROTOCOL_VERSION;
use coroom_proto::relay::{COOKIE_LEN, ErrorCode, Frame};

use super::hook::Route;
use super::{
    BIND_TIMEOUT, BindingState, FIRST_RETRY, MAX_RETRY, REFRESH_INTERVAL, RelayHook, RelayParams,
    SendRaw, bind_mac, bound_mac, mac_eq, token_id,
};
use crate::TransportError;

pub(super) async fn handshake(
    io: &dyn SendRaw,
    frames: &mut mpsc::UnboundedReceiver<Vec<u8>>,
    relay: SocketAddr,
    params: &RelayParams,
) -> Result<u32, TransportError> {
    let id = token_id(&params.token);
    let deadline = tokio::time::Instant::now() + BIND_TIMEOUT;
    let allocate = Frame::Allocate {
        version: PROTOCOL_VERSION,
        token_id: id,
    }
    .encode();
    let mut retry = FIRST_RETRY;
    let mut request = allocate.clone();
    let mut cookie: Option<[u8; COOKIE_LEN]> = None;
    loop {
        io.send_raw(relay, &request);
        let wait = tokio::time::Instant::now() + retry;
        loop {
            let frame = tokio::select! {
                frame = frames.recv() => frame,
                () = tokio::time::sleep_until(wait.min(deadline)) => break,
            };
            let Some(frame) = frame else {
                return Err(TransportError::Protocol("binding cancelled".to_owned()));
            };
            match Frame::parse(&frame) {
                Some(Frame::Challenge {
                    token_id: echoed,
                    cookie: fresh,
                }) if echoed == id => {
                    cookie = Some(fresh);
                    request = Frame::Bind {
                        version: PROTOCOL_VERSION,
                        token_id: id,
                        cookie: fresh,
                        mac: bind_mac(&params.token, &id, &fresh),
                    }
                    .encode();
                    retry = FIRST_RETRY;
                    break;
                }
                Some(Frame::Bound {
                    cookie: echoed,
                    peer,
                    lifetime_s,
                    mac,
                }) if Some(echoed) == cookie => {
                    if mac_eq(&mac, &bound_mac(&params.token, &echoed, peer, lifetime_s)) {
                        return Ok(peer);
                    }
                    warn!("relay reply with a signature that does not match");
                }
                Some(Frame::Error(ErrorCode::BadSignature)) if cookie.is_some() => {
                    cookie = None;
                    request = allocate.clone();
                    break;
                }
                Some(Frame::Error(ErrorCode::NotBound)) => {}
                Some(Frame::Error(code)) => return Err(binding_error(code)),
                _ => {}
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(TransportError::Timeout("binding with the relay"));
        }
        retry = (retry * 2).min(MAX_RETRY);
    }
}

fn binding_error(code: ErrorCode) -> TransportError {
    TransportError::Protocol(match code {
        ErrorCode::Version => "the relay speaks another protocol version".to_owned(),
        ErrorCode::UnknownToken => "the relay does not recognise the token".to_owned(),
        ErrorCode::BadSignature => "the relay rejected the binding signature".to_owned(),
        ErrorCode::NotBound => "the relay does not have the binding".to_owned(),
        ErrorCode::Quota => "the room used up its relay quota".to_owned(),
        ErrorCode::Other(code) => format!("the relay rejected the binding (code {code})"),
    })
}

pub(super) async fn keep_alive(
    io: &dyn SendRaw,
    hook: &RelayHook,
    frames: &mut mpsc::UnboundedReceiver<Vec<u8>>,
    relay: SocketAddr,
    params: &RelayParams,
    state: &watch::Sender<BindingState>,
) {
    let refresh = Frame::Refresh.encode();
    let mut tick = tokio::time::interval(REFRESH_INTERVAL);
    tick.tick().await;
    loop {
        let lost = tokio::select! {
            _ = tick.tick() => {
                io.send_raw(relay, &refresh);
                None
            }
            frame = frames.recv() => match frame.as_deref().and_then(Frame::parse) {
                Some(Frame::Error(code)) => Some(code),
                Some(_) => None,
                None => return,
            },
        };
        let Some(code) = lost else {
            continue;
        };
        if matches!(code, ErrorCode::NotBound) {
            match handshake(io, frames, relay, params).await {
                Ok(peer) => {
                    hook.set_route(Some(Route { relay, bound: true }));
                    let _ = state.send(BindingState::Bound { peer });
                    continue;
                }
                Err(err) => debug!(error = %err, "could not redo the binding with the relay"),
            }
        }
        warn!(?code, "the relay dropped the binding");
        hook.set_route(Some(Route {
            relay,
            bound: false,
        }));
        let _ = state.send(BindingState::Lost(code));
        return;
    }
}
