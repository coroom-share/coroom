use std::borrow::Cow;
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tracing::debug;
use wtransport_proto::frame::Frame;
use wtransport_proto::headers::Headers;

use crate::TransportError;

mod wire;

use wire::{
    FRAME_HEADERS, FRAME_SETTINGS, FRAME_WEBTRANSPORT_STREAM, STREAM_TYPE_CONTROL, client_settings,
    frame, put_varint, read_frame, read_varint, server_supports_webtransport,
};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) struct Session {
    conn: quinn::Connection,
    session_id: u64,
    _control: quinn::SendStream,
    _connect: (quinn::SendStream, quinn::RecvStream),
    uni_task: JoinHandle<()>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.uni_task.abort();
    }
}

impl Session {
    pub(crate) async fn connect(
        conn: quinn::Connection,
        authority: &str,
        path: &str,
    ) -> Result<Self, TransportError> {
        let (settings_tx, settings_rx) = oneshot::channel();
        let uni_task = tokio::spawn(read_server_streams(conn.clone(), settings_tx));

        let mut control = conn.open_uni().await?;
        control.write_all(&client_settings()).await?;

        let settings = tokio::time::timeout(HANDSHAKE_TIMEOUT, settings_rx)
            .await
            .map_err(|_| TransportError::Timeout("server HTTP/3 SETTINGS"))?
            .map_err(|_| TransportError::Closed)?;
        if !server_supports_webtransport(&settings) {
            return Err(TransportError::Protocol(
                "the server does not support WebTransport".to_owned(),
            ));
        }

        let (mut send, mut recv) = conn.open_bi().await?;
        let session_id = u64::from(send.id());
        let headers: Headers = [
            (":method", "CONNECT"),
            (":scheme", "https"),
            (":protocol", "webtransport"),
            (":authority", authority),
            (":path", path),
        ]
        .into_iter()
        .collect();
        let request = headers.generate_frame();
        send.write_all(&frame(FRAME_HEADERS, request.payload()))
            .await?;

        let status = tokio::time::timeout(HANDSHAKE_TIMEOUT, read_status(&mut recv))
            .await
            .map_err(|_| TransportError::Timeout("WebTransport CONNECT response"))??;
        if status.as_deref() != Some("200") {
            return Err(TransportError::Protocol(format!(
                "the server refused the WebTransport session (status {})",
                status.as_deref().unwrap_or("unknown")
            )));
        }
        Ok(Self {
            conn,
            session_id,
            _control: control,
            _connect: (send, recv),
            uni_task,
        })
    }

    pub(crate) fn connection(&self) -> &quinn::Connection {
        &self.conn
    }

    pub(crate) async fn open_bi(
        &self,
    ) -> Result<(quinn::SendStream, quinn::RecvStream), TransportError> {
        let (mut send, recv) = self.conn.open_bi().await?;
        let mut header = Vec::with_capacity(9);
        put_varint(&mut header, FRAME_WEBTRANSPORT_STREAM);
        put_varint(&mut header, self.session_id);
        send.write_all(&header).await?;
        Ok((send, recv))
    }
}

async fn read_status(recv: &mut quinn::RecvStream) -> Result<Option<String>, TransportError> {
    loop {
        let (kind, payload) = read_frame(recv).await?;
        if kind != FRAME_HEADERS {
            continue;
        }
        let headers = Headers::with_frame(&Frame::new_headers(Cow::Borrowed(&payload)))
            .map_err(|err| TransportError::Protocol(format!("QPACK: {err:?}")))?;
        return Ok(headers.get(":status").map(str::to_owned));
    }
}

async fn read_server_streams(conn: quinn::Connection, settings: oneshot::Sender<Vec<u8>>) {
    let mut settings = Some(settings);
    while let Ok(mut recv) = conn.accept_uni().await {
        let Ok(kind) = read_varint(&mut recv).await else {
            continue;
        };
        if kind == STREAM_TYPE_CONTROL {
            match read_frame(&mut recv).await {
                Ok((FRAME_SETTINGS, payload)) => {
                    if let Some(tx) = settings.take() {
                        let _ = tx.send(payload);
                    }
                }
                Ok((other, _)) => {
                    debug!(
                        kind = other,
                        "the HTTP/3 control stream does not start with SETTINGS"
                    );
                    return;
                }
                Err(_) => return,
            }
        }
        tokio::spawn(
            async move { while let Ok(Some(_)) = recv.read_chunk(64 * 1024, true).await {} },
        );
    }
}

#[cfg(test)]
mod tests;
