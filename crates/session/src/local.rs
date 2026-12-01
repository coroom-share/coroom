use std::sync::Arc;

use crate::latency::{LatencyLedger, LatencySummary};
use crate::loopback::{FrameSink, LoopbackConfig, LoopbackPipeline};
use crate::{GuestId, Permissions, Role, Session, SessionError, SessionState, capture, codec};

struct PipelineParts {
    capturer: Box<dyn capture::Capturer>,
    encoder: Box<dyn codec::Encoder>,
    decoder: Box<dyn codec::Decoder>,
    sink: Box<dyn FrameSink>,
    config: LoopbackConfig,
}

pub struct LocalSession {
    state: SessionState,
    parts: Option<PipelineParts>,
    pipeline: Option<LoopbackPipeline>,
    ledger: Arc<LatencyLedger>,
    summary: Option<LatencySummary>,
}

impl LocalSession {
    pub fn new(
        capturer: Box<dyn capture::Capturer>,
        encoder: Box<dyn codec::Encoder>,
        decoder: Box<dyn codec::Decoder>,
        sink: Box<dyn FrameSink>,
        ledger: Arc<LatencyLedger>,
        config: LoopbackConfig,
    ) -> Self {
        Self {
            state: SessionState::Idle,
            parts: Some(PipelineParts {
                capturer,
                encoder,
                decoder,
                sink,
                config,
            }),
            pipeline: None,
            ledger,
            summary: None,
        }
    }

    pub fn ledger(&self) -> &Arc<LatencyLedger> {
        &self.ledger
    }

    pub fn pipeline(&self) -> Option<&LoopbackPipeline> {
        self.pipeline.as_ref()
    }

    pub fn summary(&self) -> Option<&LatencySummary> {
        self.summary.as_ref()
    }

    fn transition(&mut self, to: SessionState) -> Result<(), SessionError> {
        if !self.state.can_transition_to(to) {
            return Err(SessionError::InvalidTransition {
                from: self.state,
                to,
            });
        }
        self.state = to;
        Ok(())
    }
}

impl Session for LocalSession {
    fn role(&self) -> Role {
        Role::Host
    }

    fn state(&self) -> SessionState {
        self.state
    }

    fn start(&mut self) -> Result<(), SessionError> {
        self.transition(SessionState::Connecting)?;
        let Some(parts) = self.parts.take() else {
            self.state = SessionState::Closed;
            return Err(SessionError::Media("the pipeline was already used".into()));
        };
        match LoopbackPipeline::start(
            parts.capturer,
            parts.encoder,
            parts.decoder,
            parts.sink,
            Arc::clone(&self.ledger),
            parts.config,
        ) {
            Ok(pipeline) => {
                self.pipeline = Some(pipeline);
                self.transition(SessionState::Active)
            }
            Err(err) => {
                self.state = SessionState::Closed;
                Err(SessionError::Media(err.to_string()))
            }
        }
    }

    fn set_paused(&mut self, paused: bool) -> Result<(), SessionError> {
        self.transition(if paused {
            SessionState::Paused
        } else {
            SessionState::Active
        })
    }

    fn set_permissions(
        &mut self,
        guest: GuestId,
        _permissions: Permissions,
    ) -> Result<(), SessionError> {
        Err(SessionError::UnknownGuest(guest))
    }

    fn kick(&mut self, guest: GuestId) -> Result<(), SessionError> {
        Err(SessionError::UnknownGuest(guest))
    }

    fn close(&mut self) {
        if let Some(pipeline) = self.pipeline.take() {
            self.summary = Some(pipeline.stop());
        }
        self.parts = None;
        self.state = SessionState::Closed;
    }
}
