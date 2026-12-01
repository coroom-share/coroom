use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::Notify;

use super::DATAGRAM_QUEUE;

#[derive(Debug, Default)]
pub(super) struct DatagramQueue {
    queue: Mutex<VecDeque<(Instant, Bytes)>>,
    notify: Notify,
    cond: Condvar,
    closed: AtomicBool,
    dropped: AtomicU64,
}

impl DatagramQueue {
    pub(super) fn push(&self, datagram: Bytes, arrival: Instant) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.push_back((arrival, datagram));
            if queue.len() > DATAGRAM_QUEUE {
                queue.pop_front();
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
        self.notify.notify_one();
        self.cond.notify_one();
    }

    pub(super) fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.notify.notify_one();
        self.cond.notify_all();
    }

    pub(super) fn pop_blocking(&self, timeout: Duration) -> Result<Option<Bytes>, ()> {
        let deadline = Instant::now() + timeout;
        let mut queue = self.queue.lock().map_err(|_| ())?;
        loop {
            if let Some((_, datagram)) = queue.pop_front() {
                return Ok(Some(datagram));
            }
            if self.closed.load(Ordering::Acquire) {
                return Err(());
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(None);
            }
            queue = self
                .cond
                .wait_timeout(queue, deadline - now)
                .map_err(|_| ())?
                .0;
        }
    }

    pub(super) async fn pop(&self) -> Option<(Instant, Bytes)> {
        loop {
            if let Some(datagram) = self.queue.lock().ok().and_then(|mut q| q.pop_front()) {
                return Some(datagram);
            }
            if self.closed.load(Ordering::Acquire) {
                self.notify.notify_one();
                return None;
            }
            self.notify.notified().await;
        }
    }

    pub(super) fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
pub(super) struct TrackQueues {
    pub(super) media: DatagramQueue,
    pub(super) input: DatagramQueue,
    pub(super) audio: DatagramQueue,
    pub(super) control: DatagramQueue,
    pub(super) received: AtomicU64,
}

impl TrackQueues {
    fn route(&self, datagram: Bytes, arrival: Instant) {
        self.received.fetch_add(1, Ordering::Relaxed);
        let queue = if coroom_proto::input::is_input_datagram(&datagram) {
            &self.input
        } else if coroom_proto::audio::is_audio_datagram(&datagram) {
            &self.audio
        } else if coroom_proto::control::is_control_datagram(&datagram) {
            &self.control
        } else {
            &self.media
        };
        queue.push(datagram, arrival);
    }

    fn close(&self) {
        for queue in [&self.media, &self.input, &self.audio, &self.control] {
            queue.close();
        }
    }
}

pub(super) async fn route_datagrams(conn: quinn::Connection, queues: Arc<TrackQueues>) {
    while let Ok(datagram) = conn.read_datagram().await {
        queues.route(datagram, Instant::now());
    }
    queues.close();
}
