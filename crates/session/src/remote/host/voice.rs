use std::sync::Arc;
use std::time::Instant;

use coroom_transport::PeerConnection;
use coroom_transport::proto::media::{ObjectHeader, Track};

use super::ctx::HostCtx;
use super::sound::{send_to, voice_permitted};
use crate::GuestId;
use crate::latency::AudioTrack;
use crate::remote::SessionWarning;
use crate::remote::audio::{AudioReader, Packet};
use crate::remote::lock;

pub(super) fn voice_reader(ctx: &Arc<HostCtx>, conn: PeerConnection, only: GuestId) {
    let core = Arc::clone(&ctx.core);
    let thread_ctx = Arc::clone(ctx);
    let mut decryptor = core.ring.decryptor();
    let mut plain = Vec::with_capacity(2048);
    let mut permitted = Vec::with_capacity(16);
    let mut reported = false;
    let reader = AudioReader::spawn(&core, conn, move |datagram| {
        let (ctx, core) = (&thread_ctx, &thread_ctx.core);
        let arrived = Instant::now();
        let Ok((header, payload)) = ObjectHeader::parse_datagram(&datagram) else {
            return;
        };
        if header.track != Track::Voice {
            return;
        }
        let own = if core.sframe {
            let expected = lock(&core.guests).get(&only).map(|status| status.leaf);
            match decryptor
                .decrypt_into(payload, &mut plain)
                .map(|(info, _)| info)
            {
                Ok(info)
                    if info.track == Track::Voice as u8 && Some(info.sender_leaf) == expected =>
                {
                    true
                }
                Ok(info) => {
                    if !std::mem::replace(&mut reported, true) {
                        tracing::warn!(
                            guest = only.0,
                            expected = ?expected,
                            leaf = info.sender_leaf,
                            track = info.track,
                            "voice from this guest dropped: sealed by another leaf"
                        );
                    }
                    false
                }
                Err(err) => {
                    tracing::debug!(guest = only.0, error = %err, "voice frame not decrypted");
                    false
                }
            }
        } else {
            plain.clear();
            plain.extend_from_slice(payload);
            true
        };
        if !own {
            return;
        }
        voice_permitted(core, &mut permitted);
        if !permitted.contains(&only) {
            return;
        }
        send_to(&lock(&ctx.links), &datagram, Some(only));
        if let Some(tx) = lock(&core.audio_tx).as_ref()
            && let Some(packet) = Packet::parse(AudioTrack::Voice, only.0, &plain, arrived)
        {
            let _ = tx.try_send(packet);
        }
    });
    if let Err(err) = reader {
        core.warn_with(SessionWarning::NoVoice, err);
    }
}
