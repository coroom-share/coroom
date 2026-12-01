use tokio::sync::mpsc;

use coroom_proto::codec::{self, FrameBuffer};
use coroom_proto::control::{ControlMessage, Hello};

use super::CONTROL_QUEUE;
use crate::TransportError;

#[derive(Debug)]
pub struct ControlStream {
    pub sender: ControlSender,
    pub receiver: ControlReceiver,
    peer: Hello,
}

impl ControlStream {
    pub(super) fn new(send: quinn::SendStream, receiver: ControlReceiver, peer: Hello) -> Self {
        Self {
            sender: ControlSender::spawn(send),
            receiver,
            peer,
        }
    }

    pub fn peer_hello(&self) -> &Hello {
        &self.peer
    }

    pub fn split(self) -> (ControlSender, ControlReceiver, Hello) {
        (self.sender, self.receiver, self.peer)
    }
}

#[derive(Debug, Clone)]
pub struct ControlSender {
    tx: mpsc::Sender<Vec<u8>>,
}

pub(crate) fn spawn_writer(mut send: quinn::SendStream) -> mpsc::Sender<Vec<u8>> {
    let (tx, mut rx) = mpsc::channel::<Vec<u8>>(CONTROL_QUEUE);
    tokio::spawn(async move {
        while let Some(frame) = rx.recv().await {
            if send.write_all(&frame).await.is_err() {
                return;
            }
        }
        let _ = send.finish();
    });
    tx
}

impl ControlSender {
    pub(crate) fn spawn(send: quinn::SendStream) -> Self {
        Self {
            tx: spawn_writer(send),
        }
    }

    pub fn send(&self, message: &ControlMessage) -> Result<(), TransportError> {
        let frame = codec::encode(message)?;
        self.tx.try_send(frame).map_err(|err| match err {
            mpsc::error::TrySendError::Full(_) => {
                TransportError::Protocol("the control queue is full".to_owned())
            }
            mpsc::error::TrySendError::Closed(_) => TransportError::Closed,
        })
    }

    pub async fn send_wait(&self, message: &ControlMessage) -> Result<(), TransportError> {
        let frame = codec::encode(message)?;
        self.tx
            .send(frame)
            .await
            .map_err(|_| TransportError::Closed)
    }
}

#[derive(Debug)]
pub struct ControlReceiver {
    recv: quinn::RecvStream,
    buffer: FrameBuffer,
}

impl ControlReceiver {
    pub(crate) fn new(recv: quinn::RecvStream) -> Self {
        Self {
            recv,
            buffer: FrameBuffer::new(),
        }
    }

    pub async fn recv(&mut self) -> Result<Option<ControlMessage>, TransportError> {
        loop {
            if let Some(message) = self.buffer.next_message::<ControlMessage>()? {
                return Ok(Some(message));
            }
            match self
                .recv
                .read_chunk(codec::MAX_MESSAGE_LEN, true)
                .await
                .map_err(|err| TransportError::Protocol(err.to_string()))?
            {
                Some(chunk) => self.buffer.extend(&chunk.bytes),
                None if self.buffer.pending() == 0 => return Ok(None),
                None => return Err(TransportError::Closed),
            }
        }
    }
}
