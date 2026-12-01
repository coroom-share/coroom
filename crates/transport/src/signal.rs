use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::mpsc;

use coroom_proto::codec::{self, FrameBuffer};
use coroom_proto::signal::SignalMessage;
use coroom_proto::{Alpn, PROTOCOL_VERSION};

use crate::TransportError;
use crate::eyeballs::first_to_connect;
use crate::quic::{Endpoint, canonical, spawn_writer};
use crate::tls::ServerTrust;
use crate::webtransport::Session;

mod url;

pub use url::{SIGNAL_PATH, ServerUrl};

#[derive(Debug, Clone)]
pub struct SignalSender {
    tx: Arc<Mutex<mpsc::Sender<Vec<u8>>>>,
}

impl SignalSender {
    fn new(tx: mpsc::Sender<Vec<u8>>) -> Self {
        Self {
            tx: Arc::new(Mutex::new(tx)),
        }
    }

    pub async fn send(&self, message: &SignalMessage) -> Result<(), TransportError> {
        let frame = codec::encode(message)?;
        let tx = self
            .tx
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        tx.send(frame).await.map_err(|_| TransportError::Closed)
    }

    pub fn adopt(&self, other: &SignalSender) {
        let tx = other
            .tx
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        *self.tx.lock().unwrap_or_else(PoisonError::into_inner) = tx;
    }
}

pub struct SignalClient {
    session: Session,
    sender: SignalSender,
    recv: quinn::RecvStream,
    buffer: FrameBuffer,
    observed: SocketAddr,
    server_addr: SocketAddr,
}

impl std::fmt::Debug for SignalClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignalClient")
            .field("server", &self.server_addr)
            .field("observed", &self.observed)
            .finish_non_exhaustive()
    }
}

impl SignalClient {
    pub async fn connect(
        server_url: &str,
        token: &str,
        endpoint: &Endpoint,
        trust: &ServerTrust,
    ) -> Result<Self, TransportError> {
        let url = ServerUrl::parse(server_url)?;
        let local = endpoint.local_addr()?;
        let mut addrs: Vec<SocketAddr> = tokio::net::lookup_host((url.host.as_str(), url.port))
            .await?
            .map(canonical)
            .collect();
        if local.is_ipv4() {
            addrs.retain(SocketAddr::is_ipv4);
        }
        if addrs.is_empty() {
            return Err(TransportError::InvalidUrl(format!(
                "{server_url}: does not resolve"
            )));
        }
        let host = url.host.as_str();
        let (connection, server_addr) = first_to_connect(host, addrs, |addr| {
            Box::pin(async move {
                let (connection, _) = endpoint
                    .connect_server(addr, host, trust, Alpn::Http3)
                    .await?;
                Ok((connection, addr))
            })
        })
        .await?;
        let session = Session::connect(connection, &url.authority, &url.path).await?;
        let (send, recv) = session.open_bi().await?;
        let sender = SignalSender::new(spawn_writer(send));
        sender
            .send(&SignalMessage::Auth {
                protocol_version: PROTOCOL_VERSION,
                token: token.to_owned(),
                device_pk: endpoint.public_key(),
            })
            .await?;
        let mut client = Self {
            session,
            sender,
            recv,
            buffer: FrameBuffer::new(),
            observed: server_addr,
            server_addr,
        };
        match client.next_event().await? {
            Some(SignalMessage::Observed { addr }) => client.observed = canonical(addr),
            Some(SignalMessage::Error { code, message }) => {
                return Err(TransportError::Rejected { code, message });
            }
            Some(other) => {
                return Err(TransportError::Protocol(format!(
                    "unexpected reply to Auth: {other:?}"
                )));
            }
            None => return Err(TransportError::Closed),
        }
        Ok(client)
    }

    pub fn observed(&self) -> SocketAddr {
        self.observed
    }

    pub fn server_addr(&self) -> SocketAddr {
        self.server_addr
    }

    pub fn sender(&self) -> SignalSender {
        self.sender.clone()
    }

    pub async fn send(&self, message: &SignalMessage) -> Result<(), TransportError> {
        self.sender.send(message).await
    }

    pub async fn next_event(&mut self) -> Result<Option<SignalMessage>, TransportError> {
        loop {
            if let Some(message) = self.buffer.next_message::<SignalMessage>()? {
                return Ok(Some(message));
            }
            match self
                .recv
                .read_chunk(codec::MAX_MESSAGE_LEN, true)
                .await
                .map_err(|err| TransportError::Protocol(err.to_string()))?
            {
                Some(chunk) => self.buffer.extend(&chunk.bytes),
                None if self.buffer.pending() == 0 => return Ok(None),
                None => return Err(TransportError::Closed),
            }
        }
    }

    pub fn rtt(&self) -> std::time::Duration {
        self.session.connection().rtt()
    }

    pub fn close(&self) {
        self.session
            .connection()
            .close(quinn::VarInt::from_u32(0), b"fin");
    }
}
