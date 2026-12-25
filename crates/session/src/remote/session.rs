mod access;
mod host_ops;
mod images;
mod lifecycle;
mod messaging;

use std::fmt;
use std::sync::Arc;
use std::thread::JoinHandle;

use coroom_capture::Capturer;
use coroom_codec::{DecoderSet, EncoderSet};
use coroom_input::InputSink;
use coroom_input::inject::{SinkOptions, platform_sink};
use coroom_transport::crypto::Identity;
use tokio::sync::mpsc;

use super::{Command, Core, GuestAudio, HostAudio, RemoteConfig};
use crate::latency::{LatencyLedger, LatencySummary};
use crate::loopback::{FrameSink, LoopbackConfig};
use crate::{Role, SessionError};

enum Parts {
    Host {
        capturer: Box<dyn Capturer>,
        encoders: EncoderSet,
        video: LoopbackConfig,
        sink: Box<dyn InputSink>,
        audio: Option<HostAudio>,
    },
    Guest {
        decoders: DecoderSet,
        sink: Box<dyn FrameSink>,
        code: String,
        frames: Option<u64>,
        audio: Option<GuestAudio>,
    },
}

pub(crate) struct Started {
    pub(crate) main: tokio::task::JoinHandle<()>,
    pub(crate) threads: Vec<(&'static str, JoinHandle<()>)>,
}

pub struct RemoteSession {
    core: Arc<Core>,
    config: Option<RemoteConfig>,
    parts: Option<Parts>,
    runtime: Option<tokio::runtime::Runtime>,
    main: Option<tokio::task::JoinHandle<()>>,
    threads: Vec<(&'static str, JoinHandle<()>)>,
    commands: Option<mpsc::UnboundedSender<Command>>,
    summary: Option<LatencySummary>,
}

impl fmt::Debug for RemoteSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemoteSession")
            .field("role", &self.core.role)
            .field("state", &self.core.state())
            .field("epoch", &self.epoch())
            .finish_non_exhaustive()
    }
}

impl RemoteSession {
    pub fn host(
        identity: Identity,
        config: RemoteConfig,
        capturer: Box<dyn Capturer>,
        encoders: EncoderSet,
        video: LoopbackConfig,
        ledger: Arc<LatencyLedger>,
    ) -> Self {
        let sink = platform_sink(SinkOptions::default());
        Self::host_with_sink(identity, config, capturer, encoders, video, ledger, sink)
    }

    pub fn host_with_sink(
        identity: Identity,
        config: RemoteConfig,
        capturer: Box<dyn Capturer>,
        encoders: EncoderSet,
        video: LoopbackConfig,
        ledger: Arc<LatencyLedger>,
        sink: Box<dyn InputSink>,
    ) -> Self {
        #[cfg(windows)]
        coroom_input::inject::windows::set_pointer_area_source(|| {
            coroom_capture::wgc::captured_area().map(|area| {
                coroom_input::inject::windows::PointerArea {
                    left: area.left,
                    top: area.top,
                    width: area.width,
                    height: area.height,
                }
            })
        });
        let parts = Parts::Host {
            capturer,
            encoders,
            video,
            sink,
            audio: None,
        };
        Self::new(Role::Host, identity, ledger, config, parts)
    }

    pub fn guest(
        identity: Identity,
        config: RemoteConfig,
        code: impl Into<String>,
        decoders: DecoderSet,
        sink: Box<dyn FrameSink>,
        frames: Option<u64>,
        ledger: Arc<LatencyLedger>,
    ) -> Self {
        let parts = Parts::Guest {
            decoders,
            sink,
            code: code.into().trim().to_ascii_uppercase(),
            frames,
            audio: None,
        };
        Self::new(Role::Guest, identity, ledger, config, parts)
    }

    pub fn with_host_audio(mut self, host_audio: HostAudio) -> Self {
        if let Some(Parts::Host { audio, .. }) = &mut self.parts {
            *audio = Some(host_audio);
        }
        self
    }

    pub fn with_guest_audio(mut self, guest_audio: GuestAudio) -> Self {
        if let Some(Parts::Guest { audio, .. }) = &mut self.parts {
            *audio = Some(guest_audio);
        }
        self
    }

    fn new(
        role: Role,
        identity: Identity,
        ledger: Arc<LatencyLedger>,
        config: RemoteConfig,
        parts: Parts,
    ) -> Self {
        let sframe = config.sframe();
        Self {
            core: Arc::new(Core::new(role, identity, ledger, sframe)),
            config: Some(config),
            parts: Some(parts),
            runtime: None,
            main: None,
            threads: Vec::new(),
            commands: None,
            summary: None,
        }
    }

    fn require_host(&self) -> Result<(), SessionError> {
        match self.core.role {
            Role::Host => Ok(()),
            Role::Guest => Err(SessionError::HostOnly),
        }
    }

    fn require_guest(&self) -> Result<(), SessionError> {
        match self.core.role {
            Role::Guest => Ok(()),
            Role::Host => Err(SessionError::GuestOnly),
        }
    }

    fn send(&self, command: Command) -> Result<(), SessionError> {
        self.commands
            .as_ref()
            .and_then(|commands| commands.send(command).ok())
            .ok_or_else(not_running)
    }
}

fn not_running() -> SessionError {
    SessionError::Network("the session is not running".into())
}
