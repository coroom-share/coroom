use tokio::sync::mpsc;
use tracing::debug;

use coroom_proto::codec;
use coroom_proto::control::{ControlMessage, Hello};

use super::{
    BiStream, ControlReceiver, ControlStream, HELLO_TIMEOUT, PeerConnection, STREAM_BLOB,
    STREAM_CONTROL, STREAM_INPUT,
};
use crate::TransportError;

impl PeerConnection {
    pub async fn open_control(&self, hello: Hello) -> Result<ControlStream, TransportError> {
        let (mut send, recv) = self.inner.conn.open_bi().await?;
        send.write_all(&[STREAM_CONTROL]).await?;
        send.write_all(&codec::encode(&ControlMessage::Hello(hello))?)
            .await?;
        let mut receiver = ControlReceiver::new(recv);
        let peer = read_hello(&mut receiver).await?;
        Ok(ControlStream::new(send, receiver, peer))
    }

    pub async fn accept_control(&self, hello: Hello) -> Result<ControlStream, TransportError> {
        let (mut send, recv) = self
            .inner
            .control
            .lock()
            .await
            .recv()
            .await
            .ok_or(TransportError::Closed)?;
        let mut receiver = ControlReceiver::new(recv);
        let peer = read_hello(&mut receiver).await?;
        send.write_all(&codec::encode(&ControlMessage::Hello(hello))?)
            .await?;
        Ok(ControlStream::new(send, receiver, peer))
    }

    pub async fn open_input(&self) -> Result<BiStream, TransportError> {
        let (mut send, recv) = self.inner.conn.open_bi().await?;
        send.write_all(&[STREAM_INPUT]).await?;
        Ok((send, recv))
    }

    pub async fn accept_input(&self) -> Result<BiStream, TransportError> {
        self.inner
            .input
            .lock()
            .await
            .recv()
            .await
            .ok_or(TransportError::Closed)
    }
}

#[derive(Clone)]
pub(super) struct StreamRoutes {
    pub(super) control: mpsc::Sender<BiStream>,
    pub(super) input: mpsc::Sender<BiStream>,
    pub(super) blob: mpsc::Sender<BiStream>,
}

async fn hand(conn: &quinn::Connection, route: &mpsc::Sender<BiStream>, stream: BiStream) {
    tokio::select! {
        _ = route.send(stream) => {}
        _ = conn.closed() => {}
    }
}

pub(super) async fn route_streams(conn: quinn::Connection, routes: StreamRoutes) {
    while let Ok((send, mut recv)) = conn.accept_bi().await {
        let routes = routes.clone();
        let conn = conn.clone();
        tokio::spawn(async move {
            let mut kind = [0u8; 1];
            let read = tokio::time::timeout(HELLO_TIMEOUT, recv.read_exact(&mut kind)).await;
            if !matches!(read, Ok(Ok(()))) {
                return;
            }
            match kind[0] {
                STREAM_CONTROL => hand(&conn, &routes.control, (send, recv)).await,
                STREAM_INPUT => hand(&conn, &routes.input, (send, recv)).await,
                STREAM_BLOB => {
                    if let Err(refused) = routes.blob.try_send((send, recv)) {
                        debug!("blob stream refused: nobody is taking them");
                        let (mut send, mut recv) = refused.into_inner();
                        let _ = recv.stop(quinn::VarInt::from_u32(2));
                        let _ = send.reset(quinn::VarInt::from_u32(2));
                    }
                }
                other => {
                    debug!(kind = other, "stream of unknown type");
                    let _ = recv.stop(quinn::VarInt::from_u32(1));
                }
            }
        });
    }
}

async fn read_hello(receiver: &mut ControlReceiver) -> Result<Hello, TransportError> {
    let message = tokio::time::timeout(HELLO_TIMEOUT, receiver.recv())
        .await
        .map_err(|_| TransportError::Timeout("control stream greeting"))??;
    match message {
        Some(ControlMessage::Hello(hello))
            if hello.protocol_version != coroom_proto::PROTOCOL_VERSION =>
        {
            Err(TransportError::Protocol(format!(
                "the peer speaks protocol version {} and this one is {}",
                hello.protocol_version,
                coroom_proto::PROTOCOL_VERSION
            )))
        }
        Some(ControlMessage::Hello(hello)) => Ok(hello),
        Some(_) => Err(TransportError::Protocol(
            "the control stream does not start with Hello".to_owned(),
        )),
        None => Err(TransportError::Closed),
    }
}
