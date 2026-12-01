use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use coroom_transport::crypto::input::Channel;
use coroom_transport::media::MediaSender;
use coroom_transport::proto::input::{
    InputMessage, InputPacket, STREAM_PREAMBLE_LEN, StreamFrames, parse_datagram,
    parse_stream_preamble,
};
use coroom_transport::{PeerConnection, RecvStream, SendStream};
use tracing::debug;

use super::{HostInput, Job, KEY_WAIT, MAX_NEGATIVE_US};
use crate::GuestId;
use crate::remote::SessionWarning;
use crate::remote::{Core, lock};

fn latency_us(clock: &MediaSender, received: Instant, sent_us: u32) -> Option<u64> {
    if sent_us == 0 {
        return None;
    }
    let now = clock.clock_us(received) as u32;
    let delta = i64::from(now.wrapping_sub(sent_us) as i32);
    (delta >= -MAX_NEGATIVE_US).then(|| delta.max(0) as u64)
}

pub(super) async fn datagram_reader(
    input: Arc<HostInput>,
    conn: PeerConnection,
    only: Option<GuestId>,
    clock: Arc<MediaSender>,
) {
    let mut out = Vec::with_capacity(256);
    while let Ok(datagram) = conn.read_input_datagram().await {
        let received = Instant::now();
        let Ok((key_id, sealed)) = parse_datagram(&datagram) else {
            continue;
        };
        let packet = input
            .key(key_id)
            .filter(|(guest, _)| only.is_none_or(|only| only == *guest))
            .and_then(|(guest, cipher)| {
                let mut cipher = lock(&cipher);
                let opened = cipher.open(sealed, &mut out).ok()?;
                (opened.channel == Channel::Datagram).then_some(())?;
                InputPacket::from_bytes(opened.plaintext)
                    .ok()
                    .filter(|packet| u64::from(packet.seq) == opened.seq)
                    .map(|packet| (guest, packet))
            });
        let Some((guest, packet)) = packet else {
            input.rejected.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        input.job(Job::Packet {
            guest,
            seq: packet.seq,
            received,
            queued_us: packet.queued_us,
            network_us: latency_us(&clock, received, packet.sent_us),
            events: packet.events,
            edge_seq: packet.edge_seq,
            state: packet.state,
            pads: packet.pads,
        });
    }
}

pub(super) async fn stream_acceptor(
    input: Arc<HostInput>,
    core: Arc<Core>,
    conn: PeerConnection,
    only: Option<GuestId>,
) {
    while let Ok((send, recv)) = conn.accept_input().await {
        tokio::spawn(stream_reader(
            Arc::clone(&input),
            Arc::clone(&core),
            send,
            recv,
            only,
        ));
    }
}

async fn stream_reader(
    input: Arc<HostInput>,
    core: Arc<Core>,
    _send: SendStream,
    mut recv: RecvStream,
    only: Option<GuestId>,
) {
    let mut preamble = [0u8; STREAM_PREAMBLE_LEN];
    if !matches!(
        tokio::time::timeout(KEY_WAIT, recv.read_exact(&mut preamble)).await,
        Ok(Ok(()))
    ) {
        return;
    }
    let Ok(key_id) = parse_stream_preamble(preamble) else {
        return;
    };
    let deadline = Instant::now() + KEY_WAIT;
    let (guest, cipher) = loop {
        if let Some(found) = input.key(key_id) {
            break found;
        }
        if Instant::now() >= deadline {
            core.warn_with(
                SessionWarning::GuestInputDisabled {
                    who: only.map(|guest| core.guest_name(guest)).unwrap_or_default(),
                },
                "it did not establish the pairwise key",
            );
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    if only.is_some_and(|only| only != guest) {
        return;
    }
    let mut frames = StreamFrames::new();
    let mut out = Vec::with_capacity(256);
    while let Ok(Some(chunk)) = recv.read_chunk(64 * 1024, true).await {
        frames.extend(&chunk.bytes);
        loop {
            let sealed = match frames.next_frame() {
                Ok(Some(sealed)) => sealed,
                Ok(None) => break,
                Err(err) => {
                    debug!(error = %err, guest = guest.0, "invalid input stream");
                    return;
                }
            };
            let message = {
                let mut cipher = lock(&cipher);
                match cipher.open(&sealed, &mut out) {
                    Ok(opened) if opened.channel == Channel::Stream => {
                        InputMessage::from_bytes(opened.plaintext)
                            .ok()
                            .filter(|message| u64::from(message.seq) == opened.seq)
                    }
                    _ => None,
                }
            };
            let Some(message) = message else {
                input.rejected.fetch_add(1, Ordering::Relaxed);
                continue;
            };
            input.job(Job::Declare {
                guest,
                pads: message.pads,
            });
        }
    }
}
