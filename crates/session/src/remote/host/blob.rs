use std::sync::{Arc, Mutex};
use std::time::Instant;

use coroom_transport::bulk::BulkPacer;
use coroom_transport::proto::blob::{BlobId, BlobRefusal, BlobReply, BlobRequest};
use coroom_transport::quic::{read_blob, read_blob_frame, write_blob_frame, write_paced};
use coroom_transport::{Path, PeerConnection, RecvStream, SendStream, TransportError};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tracing::debug;

use super::ctx::HostCtx;
use super::links::VideoState;
use crate::GuestId;
use crate::remote::chat::image::{
    CHAT_IMAGE_PACE_PERIOD, CHAT_IMAGE_STALL, CHAT_IMAGE_STREAMS, CHAT_IMAGE_TRANSFER_DEADLINE,
    CHAT_IMAGE_YIELD_QUEUE, image_ceiling_kbps, room_video,
};
use crate::remote::lock;

struct Peer {
    ctx: Arc<HostCtx>,
    guest: GuestId,
    connection: PeerConnection,
    pacer: Mutex<BulkPacer>,
}

pub(super) fn blob_reader(ctx: &Arc<HostCtx>, guest: GuestId, connection: PeerConnection) {
    let peer = Arc::new(Peer {
        ctx: Arc::clone(ctx),
        guest,
        connection,
        pacer: Mutex::new(BulkPacer::new(Instant::now())),
    });
    tokio::spawn(async move {
        let streams = Arc::new(Semaphore::new(CHAT_IMAGE_STREAMS));
        while let Ok((mut send, recv)) = peer.connection.accept_blob().await {
            let permit = Arc::clone(&streams).try_acquire_owned();
            let peer = Arc::clone(&peer);
            tokio::spawn(async move {
                let served = match permit {
                    Ok(permit) => peer.serve(&mut send, recv, permit).await,
                    Err(_) => refuse(&mut send, BlobRefusal::Busy).await,
                };
                if let Err(err) = served {
                    debug!(guest = peer.guest.0, %err, "chat image transfer ended early");
                }
            });
        }
    });
}

async fn reply(send: &mut SendStream, reply: &BlobReply) -> Result<(), TransportError> {
    write_blob_frame(send, reply, CHAT_IMAGE_STALL).await
}

async fn refuse(send: &mut SendStream, refusal: BlobRefusal) -> Result<(), TransportError> {
    reply(send, &BlobReply::Refused(refusal)).await?;
    let _ = send.finish();
    Ok(())
}

impl Peer {
    async fn serve(
        &self,
        send: &mut SendStream,
        mut recv: RecvStream,
        _permit: OwnedSemaphorePermit,
    ) -> Result<(), TransportError> {
        let request = tokio::time::timeout(CHAT_IMAGE_STALL, read_blob_frame(&mut recv))
            .await
            .map_err(|_| TransportError::Timeout("blob request"))??;
        if !self.ctx.is_member(self.guest) {
            return refuse(send, BlobRefusal::NotAllowed).await;
        }
        match request {
            BlobRequest::Put { id, len } => self.put(id, len, send, &mut recv).await,
            BlobRequest::Get { id } => self.get(id, send).await,
        }
    }

    async fn put(
        &self,
        id: BlobId,
        len: u32,
        send: &mut SendStream,
        recv: &mut RecvStream,
    ) -> Result<(), TransportError> {
        let vault = &self.ctx.core.images.vault;
        let admitted = lock(vault).admit(self.guest.0, id, len, Instant::now());
        if let Err(refusal) = admitted {
            return refuse(send, refusal).await;
        }
        let body = tokio::time::timeout(
            CHAT_IMAGE_TRANSFER_DEADLINE,
            read_blob(recv, len as usize, CHAT_IMAGE_STALL, |_| {}),
        )
        .await
        .map_err(|_| TransportError::Timeout("blob upload"))
        .and_then(|body| body);
        match body {
            Ok(sealed) => {
                lock(vault).hold(self.guest.0, id, Arc::new(sealed), Instant::now());
                reply(send, &BlobReply::Stored).await?;
                let _ = send.finish();
                Ok(())
            }
            Err(err) => {
                lock(vault).abandon(self.guest.0, id);
                Err(err)
            }
        }
    }

    async fn get(&self, id: BlobId, send: &mut SendStream) -> Result<(), TransportError> {
        let sealed = lock(&self.ctx.core.images.vault).sealed(&id);
        let Some(sealed) = sealed else {
            return refuse(send, BlobRefusal::Unknown).await;
        };
        let found = BlobReply::Found {
            len: sealed.len() as u32,
        };
        reply(send, &found).await?;
        self.set_ceiling();
        let mut paced = Instant::now();
        let pace = |_| {
            if paced.elapsed() >= CHAT_IMAGE_PACE_PERIOD {
                paced = Instant::now();
                self.set_ceiling();
            }
        };
        let (to, pacer) = (&self.connection, &self.pacer);
        let sent = write_paced(to, send, &sealed, pacer, CHAT_IMAGE_STALL, pace);
        tokio::time::timeout(CHAT_IMAGE_TRANSFER_DEADLINE, sent)
            .await
            .map_err(|_| TransportError::Timeout("blob download"))??;
        let _ = send.finish();
        Ok(())
    }

    fn set_ceiling(&self) {
        let now = Instant::now();
        let mut watching = Vec::new();
        if self.ctx.core.shared.sharing() {
            for (guest, link) in &lock(&self.ctx.links).guests {
                if link.video != VideoState::Paused {
                    let (video, queue) = (link.sender.target_kbps(), link.sender.queue_delay(now));
                    watching.push((*guest == self.guest, video, queue));
                }
            }
        }
        let (video, queue) = room_video(&watching);
        let relay = (self.connection.path() == Path::Relayed).then(|| self.ctx.relay_cap_kbps());
        let mut pacer = lock(&self.pacer);
        pacer.set_ceiling_kbps(image_ceiling_kbps(video, relay));
        pacer.set_pressed(queue >= CHAT_IMAGE_YIELD_QUEUE);
    }
}
