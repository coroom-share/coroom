use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

use super::WINDOW_POLL;
use super::area::ACTIVE;
use super::monitors::list_monitors;
use super::sample::Watch;
use crate::mailbox::Mailbox;
use crate::{CaptureError, CaptureOptions, CaptureTarget, CapturedFrame, Capturer, GpuFrames};

mod fullscreen;
mod session;

struct Running {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    item: GraphicsCaptureItem,
    token: i64,
    closed_token: i64,
    mailbox: Arc<Mailbox>,
    generation: u64,
    window: Option<u64>,
    gpu: bool,
    fullscreen_watch: Option<(Instant, Arc<Mutex<Watch>>)>,
}

#[derive(Default)]
pub struct WgcCapturer {
    running: Option<Running>,
    gpu: bool,
    options: CaptureOptions,
    next_id: Arc<AtomicU64>,
}

impl WgcCapturer {
    pub fn new() -> Self {
        let _ =
            unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        Self::default()
    }
}

impl Capturer for WgcCapturer {
    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError> {
        Ok(list_monitors()?
            .into_iter()
            .map(|monitor| CaptureTarget::Monitor {
                id: monitor.handle.0 as usize as u64,
                name: monitor.name,
            })
            .collect())
    }

    fn start(&mut self, target: &CaptureTarget) -> Result<(), CaptureError> {
        self.stop();
        match target {
            CaptureTarget::Monitor { id, .. } => self.start_monitor(*id, None),
            CaptureTarget::Window { id, .. } => self.start_window(*id),
        }
    }

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError> {
        loop {
            if let Some(frame) = self.next_frame_timeout(WINDOW_POLL)? {
                return Ok(frame);
            }
        }
    }

    fn next_frame_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<CapturedFrame>, CaptureError> {
        let deadline = Instant::now() + timeout;
        loop {
            let Some(running) = &self.running else {
                return Err(CaptureError::Backend("capture not started".into()));
            };
            let left = deadline.saturating_duration_since(Instant::now());
            let wait = if running.window.is_some() {
                left.min(WINDOW_POLL)
            } else {
                left
            };
            if let Some(frame) = running.mailbox.take(Some(wait))? {
                return Ok(Some(frame));
            }
            self.check_window()?;
            if Instant::now() >= deadline {
                return Ok(None);
            }
        }
    }

    fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            tracing::info!("WGC: stopping the capture");
            let _ = running.pool.RemoveFrameArrived(running.token);
            let _ = running.item.RemoveClosed(running.closed_token);
            let _ = running.session.Close();
            let _ = running.pool.Close();
            let mut active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
            if active.is_some_and(|(generation, _)| generation == running.generation) {
                *active = None;
            }
        }
    }

    fn set_gpu_frames(&mut self, frames: GpuFrames) -> GpuFrames {
        let disabled = std::env::var("COROOM_ZERO_COPY").is_ok_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "off" | "no" | "false"
            )
        });
        self.gpu = frames == GpuFrames::D3D11 && !disabled;
        if let Some(running) = &mut self.running
            && running.gpu
            && !self.gpu
        {
            tracing::info!(
                "WGC capture: switching to CPU copies (the encoder does not read textures)"
            );
            running.mailbox.request_shm();
            running.gpu = false;
        }
        if self.gpu {
            GpuFrames::D3D11
        } else {
            GpuFrames::Off
        }
    }

    fn set_options(&mut self, options: CaptureOptions) -> CaptureOptions {
        if let Some(running) = &self.running
            && options.max_fps != self.options.max_fps
        {
            running.mailbox.set_max_fps(options.max_fps);
        }
        self.options = options;
        options
    }
}

impl Drop for WgcCapturer {
    fn drop(&mut self) {
        self.stop();
    }
}
