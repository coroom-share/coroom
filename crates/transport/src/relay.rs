use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use aws_lc_rs::{digest, hmac};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tracing::debug;

use coroom_proto::relay::{
    COOKIE_LEN, ErrorCode, MAC_LEN, TOKEN_ID_LEN, bind_message, bound_message,
};

use crate::TransportError;
use crate::quic::canonical;

mod handshake;
mod hook;

use handshake::{handshake, keep_alive};
pub use hook::RelayHook;
use hook::Route;

const FIRST_RETRY: Duration = Duration::from_millis(200);

const MAX_RETRY: Duration = Duration::from_secs(1);

pub const BIND_TIMEOUT: Duration = Duration::from_secs(5);

pub const REFRESH_INTERVAL: Duration = Duration::from_secs(10);

pub const BINDING_LIFETIME: Duration = Duration::from_secs(40);

pub fn token_id(token: &[u8]) -> [u8; TOKEN_ID_LEN] {
    let mut input = b"coroom relay id".to_vec();
    input.extend_from_slice(token);
    let hash = digest::digest(&digest::SHA256, &input);
    let mut id = [0; TOKEN_ID_LEN];
    id.copy_from_slice(&hash.as_ref()[..TOKEN_ID_LEN]);
    id
}

pub fn mac(key: &[u8], message: &[u8]) -> [u8; MAC_LEN] {
    let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), message);
    let mut out = [0; MAC_LEN];
    out.copy_from_slice(&tag.as_ref()[..MAC_LEN]);
    out
}

pub fn mac_eq(a: &[u8; MAC_LEN], b: &[u8; MAC_LEN]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn bind_mac(
    token: &[u8],
    token_id: &[u8; TOKEN_ID_LEN],
    cookie: &[u8; COOKIE_LEN],
) -> [u8; MAC_LEN] {
    mac(token, &bind_message(token_id, cookie))
}

pub fn bound_mac(
    token: &[u8],
    cookie: &[u8; COOKIE_LEN],
    peer: u32,
    lifetime_s: u16,
) -> [u8; MAC_LEN] {
    mac(token, &bound_message(cookie, peer, lifetime_s))
}

#[derive(Debug, Clone)]
pub struct RelayParams {
    pub addr: SocketAddr,
    pub token: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingState {
    Bound { peer: u32 },
    Lost(ErrorCode),
}

#[derive(Debug)]
pub struct RelayBinding {
    hook: Arc<RelayHook>,
    state: watch::Receiver<BindingState>,
    task: JoinHandle<()>,
}

impl RelayBinding {
    pub fn state(&self) -> BindingState {
        *self.state.borrow()
    }

    pub fn watch(&self) -> watch::Receiver<BindingState> {
        self.state.clone()
    }

    pub fn relay(&self) -> Option<SocketAddr> {
        self.hook.relay()
    }
}

impl Drop for RelayBinding {
    fn drop(&mut self) {
        self.task.abort();
        self.hook.set_route(None);
        self.hook.set_frames(None);
    }
}

pub(crate) async fn bind(
    io: Arc<dyn SendRaw>,
    hook: Arc<RelayHook>,
    params: RelayParams,
) -> Result<RelayBinding, TransportError> {
    let relay = canonical(params.addr);
    let (tx, mut frames) = mpsc::unbounded_channel();
    hook.set_frames(Some(tx));
    hook.set_route(Some(Route {
        relay,
        bound: false,
    }));
    let peer = match handshake(&*io, &mut frames, relay, &params).await {
        Ok(peer) => peer,
        Err(err) => {
            hook.set_route(None);
            return Err(err);
        }
    };
    hook.set_route(Some(Route { relay, bound: true }));
    debug!(%relay, peer, "bound to the relay");
    let (state_tx, state) = watch::channel(BindingState::Bound { peer });
    let task_hook = Arc::clone(&hook);
    let task = tokio::spawn(async move {
        keep_alive(&*io, &task_hook, &mut frames, relay, &params, &state_tx).await;
    });
    Ok(RelayBinding { hook, state, task })
}

pub(crate) trait SendRaw: Send + Sync + 'static {
    fn send_raw(&self, to: SocketAddr, frame: &[u8]);
}
