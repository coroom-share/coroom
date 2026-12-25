use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use coroom_proto::blob::BLOB_FRAME_MAX;
use coroom_proto::codec::{self, PREFIX_LEN};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{BiStream, PeerConnection, STREAM_BLOB};
use crate::TransportError;
use crate::bulk::{BulkPacer, PathSample};

pub const BLOB_PRIORITY: i32 = -1;

pub const BLOB_READ_CHUNK: usize = 64 * 1024;

impl PeerConnection {
    pub async fn open_blob(&self) -> Result<BiStream, TransportError> {
        let (mut send, recv) = self.inner.conn.open_bi().await?;
        let _ = send.set_priority(BLOB_PRIORITY);
        send.write_all(&[STREAM_BLOB]).await?;
        Ok((send, recv))
    }

    pub async fn accept_blob(&self) -> Result<BiStream, TransportError> {
        let mut streams = self.inner.blob.lock().await;
        let stream = tokio::select! {
            stream = streams.recv() => stream,
            _ = self.inner.conn.closed() => None,
        };
        let (send, recv) = stream.ok_or(TransportError::Closed)?;
        let _ = send.set_priority(BLOB_PRIORITY);
        Ok((send, recv))
    }

    pub fn is_closed(&self) -> bool {
        self.inner.conn.close_reason().is_some()
    }

    pub fn path_sample(&self) -> PathSample {
        let path = self.inner.conn.stats().path;
        PathSample {
            rtt: path.rtt,
            lost_packets: path.lost_packets,
        }
    }
}

pub async fn write_blob_frame<T: Serialize>(
    send: &mut quinn::SendStream,
    message: &T,
    stall: Duration,
) -> Result<(), TransportError> {
    let frame = codec::encode(message)?;
    tokio::time::timeout(stall, send.write_all(&frame))
        .await
        .map_err(|_| TransportError::Timeout("blob"))??;
    Ok(())
}

pub async fn read_blob_frame<T: DeserializeOwned>(
    recv: &mut quinn::RecvStream,
) -> Result<T, TransportError> {
    let mut prefix = [0u8; PREFIX_LEN];
    recv.read_exact(&mut prefix).await?;
    let mut body = vec![0u8; codec::body_len_within(prefix, BLOB_FRAME_MAX)?];
    recv.read_exact(&mut body).await?;
    Ok(codec::decode(&body)?)
}

pub async fn write_paced(
    conn: &PeerConnection,
    send: &mut quinn::SendStream,
    data: &[u8],
    pacer: &Mutex<BulkPacer>,
    stall: Duration,
    mut progress: impl FnMut(usize),
) -> Result<(), TransportError> {
    let mut sent = 0;
    while sent < data.len() {
        let left = data.len() - sent;
        let now = Instant::now();
        let (granted, delay) = {
            let mut pacer = pacer.lock().unwrap_or_else(PoisonError::into_inner);
            pacer.observe(now, conn.path_sample());
            (pacer.take(now, left), pacer.delay(left))
        };
        if granted == 0 {
            tokio::time::sleep(delay).await;
            continue;
        }
        tokio::time::timeout(stall, send.write_all(&data[sent..sent + granted]))
            .await
            .map_err(|_| TransportError::Timeout("blob"))??;
        sent += granted;
        progress(sent);
    }
    Ok(())
}

pub async fn read_blob(
    recv: &mut quinn::RecvStream,
    len: usize,
    stall: Duration,
    mut progress: impl FnMut(usize),
) -> Result<Vec<u8>, TransportError> {
    let mut data = Vec::with_capacity(len.min(BLOB_READ_CHUNK));
    let mut chunk = vec![0u8; len.min(BLOB_READ_CHUNK)];
    while data.len() < len {
        let want = (len - data.len()).min(BLOB_READ_CHUNK);
        tokio::time::timeout(stall, recv.read_exact(&mut chunk[..want]))
            .await
            .map_err(|_| TransportError::Timeout("blob"))??;
        data.extend_from_slice(&chunk[..want]);
        progress(data.len());
    }
    data.shrink_to_fit();
    Ok(data)
}
