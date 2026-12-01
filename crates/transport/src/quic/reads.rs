use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use bytes::Bytes;
use coroom_proto::media::ObjectHeader;

use super::PeerConnection;
use super::datagrams::DatagramQueue;
use crate::TransportError;

impl PeerConnection {
    pub fn max_packet(&self) -> usize {
        self.inner
            .conn
            .max_datagram_size()
            .map_or(0, |size| size.min(ObjectHeader::MAX_PACKET))
    }

    pub fn datagram_queued_bytes(&self) -> usize {
        self.inner
            .send_queue_capacity
            .saturating_sub(self.inner.conn.datagram_send_buffer_space())
    }

    pub fn send_datagram(&self, datagram: Bytes) -> Result<(), TransportError> {
        Ok(self.inner.conn.send_datagram(datagram)?)
    }

    pub async fn read_datagram(&self) -> Result<Bytes, TransportError> {
        self.read_datagram_timed()
            .await
            .map(|(_, datagram)| datagram)
    }

    pub async fn read_datagram_timed(&self) -> Result<(Instant, Bytes), TransportError> {
        self.inner
            .queues
            .media
            .pop()
            .await
            .ok_or_else(|| self.closed_error())
    }

    pub async fn read_input_datagram(&self) -> Result<Bytes, TransportError> {
        self.pop(&self.inner.queues.input).await
    }

    pub async fn read_control_datagram(&self) -> Result<Bytes, TransportError> {
        self.pop(&self.inner.queues.control).await
    }

    pub async fn read_audio_datagram(&self) -> Result<Bytes, TransportError> {
        self.pop(&self.inner.queues.audio).await
    }

    async fn pop(&self, queue: &DatagramQueue) -> Result<Bytes, TransportError> {
        match queue.pop().await {
            Some((_, datagram)) => Ok(datagram),
            None => Err(self.closed_error()),
        }
    }

    pub fn datagrams_received(&self) -> u64 {
        self.inner.queues.received.load(Ordering::Relaxed)
    }

    pub fn read_audio_datagram_blocking(
        &self,
        timeout: Duration,
    ) -> Result<Option<Bytes>, TransportError> {
        self.inner
            .queues
            .audio
            .pop_blocking(timeout)
            .map_err(|()| self.closed_error())
    }

    pub fn audio_datagrams_dropped(&self) -> u64 {
        self.inner.queues.audio.dropped()
    }

    pub fn datagrams_dropped(&self) -> (u64, u64) {
        let queues = &self.inner.queues;
        (queues.media.dropped(), queues.input.dropped())
    }
}
