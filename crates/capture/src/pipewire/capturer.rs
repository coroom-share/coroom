use super::input::EisSender;
use super::running::Running;
use crate::{CaptureOptions, Capturer, GpuFrames, RemoteDesktopShare, RestoreTokenSink, ShareKind};

#[derive(Default)]
pub struct PipeWireCapturer {
    pub(super) restore_token: Option<String>,
    pub(super) input_token: Option<String>,
    pub(super) running: Option<Running>,
    pub(super) kind: ShareKind,
    pub(super) gpu: GpuFrames,
    pub(super) options: CaptureOptions,
    pub(super) eis: Option<EisSender>,
    on_token: Option<RestoreTokenSink>,
}

impl PipeWireCapturer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_restore_token(token: impl Into<String>) -> Self {
        Self {
            restore_token: Some(token.into()),
            input_token: None,
            running: None,
            kind: ShareKind::Screen,
            gpu: GpuFrames::Off,
            options: CaptureOptions::default(),
            eis: None,
            on_token: None,
        }
    }

    pub fn share_remote_desktop(&mut self) -> RemoteDesktopShare {
        let (tx, rx) = std::sync::mpsc::channel();
        self.eis = Some(tx);
        RemoteDesktopShare { rx }
    }

    pub fn with_kind(mut self, kind: ShareKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn restoring(mut self, token: Option<String>) -> Self {
        self.restore_token = token;
        self
    }

    pub fn restoring_input(mut self, token: Option<String>) -> Self {
        self.input_token = token;
        self
    }

    pub fn reporting_token(mut self, sink: Option<RestoreTokenSink>) -> Self {
        self.on_token = sink;
        self
    }

    pub fn restore_token(&self) -> Option<&str> {
        self.restore_token.as_deref()
    }

    pub(super) fn adopt_token(&mut self, token_rejected: bool, fresh: Option<String>) {
        if token_rejected && self.restore_token.take().is_some() {
            tracing::info!("the saved restore token is no longer valid; forgetting it");
            if let Some(sink) = &mut self.on_token {
                sink(None);
            }
        }
        if let Some(fresh) = fresh
            && self.restore_token.as_deref() != Some(fresh.as_str())
        {
            if let Some(sink) = &mut self.on_token {
                sink(Some(fresh.clone()));
            }
            self.restore_token = Some(fresh);
        }
    }
}

pub(super) fn zero_copy_disabled() -> bool {
    std::env::var("COROOM_ZERO_COPY").is_ok_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "no" | "false"
        )
    })
}

impl Drop for PipeWireCapturer {
    fn drop(&mut self) {
        self.stop();
    }
}
