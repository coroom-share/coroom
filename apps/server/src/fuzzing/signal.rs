use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::codec;
use coroom_transport::proto::signal::SignalMessage;

use super::{DEV_TOKEN, Harness};

impl Harness {
    pub fn signal(&self, authenticate: bool, bytes: &[u8]) -> Vec<SignalMessage> {
        let hub = Arc::clone(&self.state.hub);
        let remote: SocketAddr = (Ipv4Addr::LOCALHOST, 50_000).into();
        self.runtime.block_on(async move {
            let (client, server) = tokio::io::duplex(1 << 16);
            let session = tokio::spawn(hub.run(server, remote));
            let (mut reader, mut writer) = tokio::io::split(client);
            let reading = tokio::spawn(async move {
                let mut out = Vec::new();
                let _ = reader.read_to_end(&mut out).await;
                out
            });
            if authenticate
                && let Ok(auth) = codec::encode(&SignalMessage::Auth {
                    protocol_version: PROTOCOL_VERSION,
                    token: DEV_TOKEN.to_owned(),
                    device_pk: [0; 32],
                })
            {
                let _ = writer.write_all(&auth).await;
            }
            let _ = writer.write_all(bytes).await;
            let _ = writer.shutdown().await;
            drop(writer);
            let _ = tokio::time::timeout(Duration::from_secs(5), session).await;
            let replies = tokio::time::timeout(Duration::from_secs(5), reading)
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default();
            let mut buffer = codec::FrameBuffer::new();
            buffer.extend(&replies);
            let mut messages = Vec::new();
            while let Ok(Some(message)) = buffer.next_message::<SignalMessage>() {
                messages.push(message);
            }
            messages
        })
    }
}
