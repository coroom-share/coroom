use std::time::Duration;

use coroom_proto::control::ControlMessage;
use tracing::debug;

use super::MediaSender;
use crate::media::DEFAULT_SOURCE;
use crate::media::probe::ProbeOutcome;
use crate::quic::ControlSender;

impl MediaSender {
    pub fn handle_control(
        &self,
        message: ControlMessage,
        reply: &ControlSender,
    ) -> Option<ControlMessage> {
        self.handle_control_from(DEFAULT_SOURCE, message, reply)
    }

    pub fn handle_control_from(
        &self,
        source: u64,
        message: ControlMessage,
        reply: &ControlSender,
    ) -> Option<ControlMessage> {
        match message {
            ControlMessage::Feedback(feedback) => {
                self.on_feedback_from(source, &feedback);
                None
            }
            ControlMessage::Nack {
                track,
                group,
                missing,
            } => {
                self.on_nack(track, group, &missing);
                None
            }
            ControlMessage::Ping { t } => {
                let pong = self
                    .state
                    .lock()
                    .map(|state| state.clock.pong(t))
                    .unwrap_or(ControlMessage::Pong { t, t_recv: 0 });
                if let Err(err) = reply.send(&pong) {
                    debug!(error = %err, "could not answer the Ping");
                }
                None
            }
            ControlMessage::Pong { .. } => None,
            ControlMessage::ProbeResult {
                train,
                sent,
                received,
                bytes,
                span_us,
            } => {
                let outcome = ProbeOutcome {
                    train,
                    sent,
                    received,
                    bytes,
                    span: Duration::from_micros(u64::from(span_us)),
                };
                self.on_probe_result(source, outcome);
                Some(message)
            }
            other => Some(other),
        }
    }
}
