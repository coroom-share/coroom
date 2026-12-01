use std::sync::atomic::Ordering;
use std::time::Instant;

use bytes::Bytes;
use coroom_proto::control::ControlMessage;
use tracing::debug;

use super::{MediaReceiver, NO_OFFSET};
use crate::TransportError;
use crate::media::frame::CompleteFrame;
use crate::media::{FEEDBACK_INTERVAL, PING_INTERVAL};

impl MediaReceiver {
    pub fn handle_control(&self, message: ControlMessage) -> Option<ControlMessage> {
        match message {
            ControlMessage::Pong { t, t_recv } => {
                let now = Instant::now();
                let since_origin = now.saturating_duration_since(self.origin).as_micros();
                self.last_pong_us.store(
                    i64::try_from(since_origin).unwrap_or(i64::MAX),
                    Ordering::Release,
                );
                if let Ok(mut inner) = self.inner.lock() {
                    inner.clock.on_pong(now, t, t_recv);
                    let offset = inner.clock.offset_us().unwrap_or(NO_OFFSET);
                    self.offset_us.store(offset, Ordering::Release);
                }
                None
            }
            ControlMessage::Ping { t } => {
                let pong = self
                    .inner
                    .lock()
                    .map(|inner| inner.clock.pong(t))
                    .unwrap_or(ControlMessage::Pong { t, t_recv: 0 });
                self.send_control(&pong);
                None
            }
            other => Some(other),
        }
    }

    pub async fn recv_frame(&self) -> Result<CompleteFrame, TransportError> {
        loop {
            let wake = {
                let mut inner = self
                    .inner
                    .lock()
                    .map_err(|_| TransportError::Protocol("receiver state poisoned".into()))?;
                if let Some(frame) = inner.core.pop_frame() {
                    return Ok(frame);
                }
                let wake = inner.next_feedback.min(inner.next_ping);
                inner
                    .core
                    .next_timer()
                    .map_or(wake, |timer| wake.min(timer))
            };
            let messages = tokio::select! {
                datagram = self.conn.read_datagram_timed() => {
                    let (now, datagram) = datagram?;
                    self.on_datagram(&datagram, now)
                }
                () = tokio::time::sleep_until(wake.into()) => self.on_timer(),
            };
            for message in &messages {
                self.send_control(message);
            }
        }
    }

    fn on_datagram(&self, datagram: &[u8], now: Instant) -> Vec<ControlMessage> {
        let Ok(mut inner) = self.inner.lock() else {
            return Vec::new();
        };
        let arrival = inner.clock.remote_us_i32(now);
        inner.core.push(datagram, now, arrival);
        inner.core.take_messages()
    }

    fn on_timer(&self) -> Vec<ControlMessage> {
        let now = Instant::now();
        let Ok(mut inner) = self.inner.lock() else {
            return Vec::new();
        };
        let rtt = self.conn.rtt().max(inner.clock.rtt().unwrap_or_default());
        inner.core.poll(now, rtt);
        let mut messages = inner.core.take_messages();
        if now >= inner.next_feedback {
            inner.next_feedback = now + FEEDBACK_INTERVAL;
            messages.push(ControlMessage::Feedback(inner.core.feedback()));
        }
        if now >= inner.next_ping {
            inner.next_ping = now + PING_INTERVAL;
            messages.push(inner.clock.ping());
        }
        messages
    }

    pub fn send_ping(&self) {
        let ping = self.inner.lock().ok().map(|inner| inner.clock.ping());
        if let Some(ping) = ping {
            self.send_control(&ping);
        }
    }

    pub fn send_control(&self, message: &ControlMessage) {
        if let ControlMessage::KeyframeRequest { group } = message {
            debug!(group, "keyframe request sent");
        }
        if let Err(err) = self.control.send(message) {
            debug!(error = %err, "could not send a control message");
        }
        if let Some(datagram) = coroom_proto::control::control_datagram(message)
            && let Err(err) = self.conn.send_datagram(Bytes::from(datagram))
        {
            debug!(error = %err, "could not send a control datagram");
        }
    }
}
