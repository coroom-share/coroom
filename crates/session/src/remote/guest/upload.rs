use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coroom_transport::bulk::BulkPacer;
use coroom_transport::proto::blob::{BlobReply, BlobRequest};
use coroom_transport::proto::control::ChatImage;
use coroom_transport::quic::{ControlSender, read_blob_frame, write_blob_frame, write_paced};
use coroom_transport::{Path, PeerConnection};
use tracing::debug;

use super::super::chat::image::{
    CHAT_IMAGE_PACE_PERIOD, CHAT_IMAGE_PROGRESS_PERIOD, CHAT_IMAGE_STALL, CHAT_IMAGE_UPLOAD_EXPIRY,
    ChatImageId, ImageId, Turn, image_upload_ceiling_kbps,
};
use super::super::chat::{CHAT_ECHO_EXPIRY, ChatError, send_own};
use super::super::{Core, SessionEvent, lock};

pub(crate) struct Upload {
    pub(crate) connection: PeerConnection,
    pub(crate) control: ControlSender,
    pub(crate) pacer: Arc<Mutex<BulkPacer>>,
    pub(crate) own_leaf: u32,
    pub(crate) text: String,
    pub(crate) image: ChatImage,
    pub(crate) sealed: Vec<u8>,
}

pub(crate) async fn upload_image(core: Arc<Core>, upload: Upload, turn: Turn) {
    let id = upload.image.id;
    turn.come().await;
    let sent = send(&core, upload).await;
    let left = lock(&core.images.uploads)
        .remove(&id)
        .is_some_and(|upload| upload.left);
    lock(&core.chat).settle_own_image(Instant::now(), &id, left);
    if let Err(reason) = sent {
        debug!(image = %ChatImageId(id), %reason, "chat image not sent");
        let failed = lock(&core.images.shelf).drop_outgoing(id, true);
        core.image_states(failed.map(|state| (id, state)));
    }
}

fn set_ceiling(core: &Core, pacer: &Mutex<BulkPacer>) {
    let watching =
        core.host_sharing.load(Ordering::Acquire) && !core.video_paused.load(Ordering::Acquire);
    let ceiling = {
        let link = lock(&core.link);
        let relay = (link.path == Some(Path::Relayed)).then_some(link.relay_max_kbps);
        image_upload_ceiling_kbps(if watching { link.target_kbps } else { 0 }, relay)
    };
    lock(pacer).set_ceiling_kbps(ceiling);
}

fn progress(core: &Core, id: ImageId, sent: usize) {
    let state = lock(&core.images.shelf).sent(id, sent as u32);
    if let Some(state) = state {
        core.emit(SessionEvent::ChatImage {
            id: ChatImageId(id),
            state,
        });
    }
}

async fn send(core: &Core, upload: Upload) -> Result<(), String> {
    let id = upload.image.id;
    let len = upload.sealed.len();
    let (mut send, mut recv) = upload
        .connection
        .open_blob()
        .await
        .map_err(|err| err.to_string())?;
    let request = BlobRequest::Put {
        id,
        len: len as u32,
    };
    write_blob_frame(&mut send, &request, CHAT_IMAGE_STALL)
        .await
        .map_err(|err| err.to_string())?;
    set_ceiling(core, &upload.pacer);
    let (mut told, mut paced) = (Instant::now(), Instant::now());
    let step = |sent| {
        if paced.elapsed() >= CHAT_IMAGE_PACE_PERIOD {
            paced = Instant::now();
            set_ceiling(core, &upload.pacer);
        }
        if sent == len || told.elapsed() >= CHAT_IMAGE_PROGRESS_PERIOD {
            told = Instant::now();
            progress(core, id, sent);
        }
    };
    let (to, sealed) = (&upload.connection, &upload.sealed);
    let wrote = write_paced(to, &mut send, sealed, &upload.pacer, CHAT_IMAGE_STALL, step).await;
    let _ = send.finish();
    let reply = tokio::time::timeout(CHAT_IMAGE_STALL, read_blob_frame(&mut recv))
        .await
        .map_err(|_| "the host did not confirm the upload".to_owned())?;
    match reply {
        Ok(BlobReply::Stored) => {}
        Ok(BlobReply::Refused(refusal)) => return Err(refusal.to_string()),
        Ok(BlobReply::Found { .. }) => return Err("an answer that makes no sense".to_owned()),
        Err(err) => return Err(wrote.err().unwrap_or(err).to_string()),
    }
    tokio::time::timeout(CHAT_IMAGE_UPLOAD_EXPIRY / 2, announce(core, &upload))
        .await
        .map_err(|_| "its message had to wait too long for its turn".to_owned())?
        .map_err(|err| err.to_string())?;
    let echoed = async {
        loop {
            let echoed = core.images.echoed.notified();
            if !lock(&core.images.shelf).is_outgoing(&id) {
                return;
            }
            echoed.await;
        }
    };
    tokio::time::timeout(CHAT_ECHO_EXPIRY, echoed)
        .await
        .map_err(|_| "the host did not answer with the message".to_owned())
}

fn leave(core: &Core, upload: &Upload) -> Result<(), ChatError> {
    let mut uploads = lock(&core.images.uploads);
    let Some(outgoing) = uploads.get_mut(&upload.image.id) else {
        return Err(ChatError::Failed("it was cancelled".to_owned()));
    };
    let image = Some(upload.image.clone());
    send_own(core, &upload.control, upload.own_leaf, &upload.text, image)?;
    outgoing.left = true;
    Ok(())
}

async fn announce(core: &Core, upload: &Upload) -> Result<(), ChatError> {
    loop {
        match leave(core, upload) {
            Err(ChatError::TooFast { wait_secs }) => {
                tokio::time::sleep(Duration::from_secs(wait_secs)).await;
            }
            sent => return sent,
        }
    }
}
