use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use coroom_input::capture::Allowed;
use coroom_input::gamepad::PadLink;
use coroom_input::script::ScriptTarget;
use coroom_input::send::{InputLink, InputSender};
use coroom_input::{InputEvent, Rumble};
use coroom_transport::PeerConnection;
use coroom_transport::crypto::input::{InputCipher, Role};
use coroom_transport::media::MediaReceiver;
use coroom_transport::proto::input::{PadData, stream_preamble};
use coroom_transport::proto::signal::HOST_PEER_ID;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::{GuestInput, KEY_WAIT};
use crate::remote::{Core, lock};

impl PadLink for GuestInput {
    fn event(&self, event: InputEvent) {
        GuestInput::send(self, event);
    }

    fn event_at(&self, event: InputEvent, at: Instant) {
        if let Some(sender) = lock(&self.inner.sender).as_ref() {
            sender.send_at(event, at);
        }
    }

    fn pad(&self, data: PadData) {
        if let PadData::Device { slot, .. } = &data {
            lock(&self.inner.pad_modes).remove(slot);
        }
        self.send_pad(data);
    }

    fn answered(&self, slot: u8) -> bool {
        lock(&self.inner.pad_modes).contains_key(&slot)
    }

    fn raw(&self, slot: u8) -> bool {
        self.pad_mode(slot).unwrap_or(false)
    }

    fn outputs(&self) -> Vec<(u8, Vec<u8>)> {
        lock(&self.inner.pad_outputs).drain(..).collect()
    }

    fn unplugged(&self, slot: u8) {
        tracing::info!(slot, "the guest's controller was unplugged");
        self.inner.unplugged.store(true, Ordering::Release);
    }

    fn rumble(&self, slot: u8) -> Rumble {
        lock(&self.inner.pad_rumble)
            .get(&slot)
            .copied()
            .unwrap_or(Rumble::OFF)
    }
}

impl ScriptTarget for GuestInput {
    fn send(&self, event: InputEvent) {
        GuestInput::send(self, event);
    }

    fn allowed(&self) -> Allowed {
        GuestInput::allowed(self)
    }

    fn stopped(&self) -> bool {
        self.inner.stopped.load(Ordering::Acquire)
    }
}

struct QuicLink {
    conn: PeerConnection,
    stream: UnboundedSender<Vec<u8>>,
    receiver: Arc<MediaReceiver>,
}

impl InputLink for QuicLink {
    fn send_datagram(&self, datagram: Vec<u8>) -> Result<(), String> {
        self.conn
            .send_datagram(Bytes::from(datagram))
            .map_err(|err| err.to_string())
    }

    fn send_stream(&self, frame: Vec<u8>) -> Result<(), String> {
        self.stream
            .send(frame)
            .map_err(|_| "the input stream closed".to_owned())
    }

    fn remote_clock_us(&self, at: Instant) -> Option<u64> {
        self.receiver.remote_us(at)
    }
}

pub(crate) async fn open_guest_input(
    core: &Arc<Core>,
    connection: &PeerConnection,
    receiver: &Arc<MediaReceiver>,
) -> Result<(), String> {
    let deadline = Instant::now() + KEY_WAIT;
    let secret = loop {
        if let Some(secret) = lock(&core.input_keys).get(&HOST_PEER_ID).cloned() {
            break secret;
        }
        if Instant::now() >= deadline {
            return Err("no pairwise key with the host: no input will be sent".to_owned());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    let cipher = InputCipher::from_pairwise(&secret, Role::Guest).map_err(|err| err.to_string())?;
    let open_failed =
        |err: &dyn std::fmt::Display| format!("could not open the input stream: {err}");
    let (mut send, recv) = connection
        .open_input()
        .await
        .map_err(|err| open_failed(&err))?;
    send.write_all(&stream_preamble(cipher.key_id()))
        .await
        .map_err(|err| open_failed(&err))?;
    let (tx, mut rx) = unbounded_channel::<Vec<u8>>();
    tokio::spawn(async move {
        let _recv = recv;
        while let Some(frame) = rx.recv().await {
            if send.write_all(&frame).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });
    let link = QuicLink {
        conn: connection.clone(),
        stream: tx,
        receiver: Arc::clone(receiver),
    };
    let sender = InputSender::spawn(Arc::new(link), Arc::new(Mutex::new(cipher)))
        .map_err(|err| err.to_string())?;
    core.guest_input.set_sender(Some(sender));
    Ok(())
}
