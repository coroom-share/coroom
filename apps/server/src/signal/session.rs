use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot};
use tracing::debug;

use coroom_transport::proto::codec::{self, FrameBuffer};
use coroom_transport::proto::signal::{Activity, SignalMessage};

use super::state::SessionId;
use super::{AUTH_TIMEOUT, Hub, MAX_SIGNAL_MESSAGE, SESSION_QUEUE, error};

const WRITER_GRACE: Duration = Duration::from_secs(2);

const READ_CHUNK: usize = 16 * 1024;

impl Hub {
    pub async fn run<S>(self: Arc<Self>, stream: S, remote: SocketAddr)
    where
        S: AsyncRead + AsyncWrite + Send + 'static,
    {
        let (mut reader, mut writer) = tokio::io::split(stream);
        let (tx, mut rx) = mpsc::channel::<SignalMessage>(SESSION_QUEUE);
        let writer_task = tokio::spawn(async move {
            while let Some(message) = rx.recv().await {
                let Ok(frame) = codec::encode(&message) else {
                    continue;
                };
                if writer.write_all(&frame).await.is_err() {
                    break;
                }
            }
            let _ = writer.shutdown().await;
        });
        let mut buffer = FrameBuffer::with_max(MAX_SIGNAL_MESSAGE);
        let auth = tokio::time::timeout(AUTH_TIMEOUT, read_message(&mut reader, &mut buffer))
            .await
            .ok()
            .flatten();
        let account = match self.authenticate(auth).await {
            Ok(account) => account,
            Err((code, message)) => {
                debug!(%remote, "signalling rejected");
                let _ = tx.send(error(code, message)).await;
                drop(tx);
                let _ = writer_task.await;
                return;
            }
        };
        let (close_tx, mut close_rx) = oneshot::channel();
        let user = account.user;
        let Some((session, first)) = self.register(tx.clone(), close_tx, account) else {
            return;
        };
        let _ = tx.send(SignalMessage::Observed { addr: remote }).await;
        if let Some(user) = user {
            self.greet(&tx, session, user, first).await;
        }
        debug!(%remote, session, ?user, "signalling session open");
        loop {
            let message = tokio::select! {
                message = read_message(&mut reader, &mut buffer) => message,
                _ = &mut close_rx => None,
            };
            let Some(message) = message else { break };
            match self.handle(session, message).await {
                Ok(replies) => {
                    for reply in replies {
                        if tx.send(reply).await.is_err() {
                            break;
                        }
                    }
                }
                Err((code, message)) => {
                    if tx.send(error(code, message)).await.is_err() {
                        break;
                    }
                }
            }
        }
        let left = self.leave(session);
        if let Some(user) = left.last {
            let friends = self.friend_ids(Some(user)).await;
            self.announce(user, &friends, false);
        }
        for user in left.changed {
            self.announce_activity(user).await;
        }
        drop(tx);
        let _ = tokio::time::timeout(WRITER_GRACE, writer_task).await;
        debug!(session, "signalling session closed");
    }

    async fn greet(
        &self,
        tx: &mpsc::Sender<SignalMessage>,
        session: SessionId,
        user: i64,
        first: bool,
    ) {
        let friends = self.friend_ids(Some(user)).await;
        if first {
            self.announce(user, &friends, true);
        }
        for friend in &friends {
            if !self.is_online(*friend) {
                continue;
            }
            let user = u64::try_from(*friend).unwrap_or(0);
            let _ = tx
                .send(SignalMessage::Presence { user, online: true })
                .await;
            let activity = self.activity(*friend);
            if activity != Activity::Idle {
                let _ = tx.send(SignalMessage::Activity { user, activity }).await;
            }
        }
        let rooms = self
            .inner
            .lock()
            .map(|inner| inner.own_rooms(user, session))
            .unwrap_or_default();
        let _ = tx.send(SignalMessage::OwnRooms { rooms }).await;
    }
}

pub(super) async fn read_message<R>(
    reader: &mut R,
    buffer: &mut FrameBuffer,
) -> Option<SignalMessage>
where
    R: AsyncRead + Unpin,
{
    let mut chunk = vec![0u8; READ_CHUNK];
    loop {
        match buffer.next_message::<SignalMessage>() {
            Ok(Some(message)) => return Some(message),
            Ok(None) => {}
            Err(err) => {
                debug!(error = %err, "invalid signalling message");
                return None;
            }
        }
        let read = reader.read(&mut chunk).await.ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend(&chunk[..read]);
    }
}
