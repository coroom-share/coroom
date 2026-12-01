use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use pipewire as pw;

use super::backend;
use super::capturer::{PipeWireCapturer, zero_copy_disabled};
use super::diag::StreamDiag;
use super::portal::{TARGET_NAME, sources};
use super::running::Running;
use super::session::spawn_portal;
use super::stream::run_stream;
use crate::mailbox::Mailbox;
use crate::{
    CaptureError, CaptureOptions, CaptureTarget, CapturedFrame, Capturer, CursorUpdate, GpuFrames,
};

impl PipeWireCapturer {
    fn running(&mut self) -> Result<&mut Running, CaptureError> {
        self.running
            .as_mut()
            .ok_or_else(|| backend("capture not started"))
    }
}

impl Capturer for PipeWireCapturer {
    fn start_may_wait_for_user(&self) -> bool {
        true
    }

    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError> {
        Ok(vec![CaptureTarget::Monitor {
            id: 0,
            name: TARGET_NAME.to_owned(),
        }])
    }

    fn start(&mut self, _target: &CaptureTarget) -> Result<(), CaptureError> {
        self.stop();
        let opened = spawn_portal(
            self.restore_token.clone(),
            self.input_token.clone(),
            self.eis.clone(),
            sources(self.kind),
        );
        let (portal, portal_stop, portal_thread) = match opened {
            Ok(opened) => opened,
            Err(failed) => {
                self.adopt_token(failed.token_rejected, None);
                return Err(failed.error);
            }
        };
        self.adopt_token(portal.token_rejected, portal.restore_token);
        if portal.input_token.is_some() {
            self.input_token = portal.input_token;
        }
        let mailbox = Arc::new(Mailbox::default());
        let diag = Arc::new(StreamDiag::default());
        let (quit, quit_rx) = pw::channel::channel::<()>();
        let (renegotiate, renegotiate_rx) = pw::channel::channel::<()>();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let stream_mailbox = Arc::clone(&mailbox);
        let stream_diag = Arc::clone(&diag);
        let node = (portal.fd, portal.node_id);
        let setup = (self.gpu.clone(), self.options);
        tracing::info!(
            node_id = node.1,
            dmabuf_modifiers = match &self.gpu {
                GpuFrames::DmaBuf { modifiers } => modifiers.len(),
                _ => 0,
            },
            max_fps = self.options.max_fps,
            hdr = self.options.hdr,
            "PipeWire: connecting to the portal node"
        );
        let stream_thread = thread::Builder::new()
            .name("pipewire".into())
            .spawn(move || {
                run_stream(
                    node,
                    setup,
                    stream_mailbox,
                    stream_diag,
                    (quit_rx, renegotiate_rx),
                    ready_tx,
                )
            });
        let stream_thread = match stream_thread {
            Ok(handle) => handle,
            Err(err) => {
                let _ = portal_stop.send(());
                let _ = portal_thread.join();
                return Err(backend(format!(
                    "could not create the PipeWire thread: {err}"
                )));
            }
        };
        let ready = ready_rx
            .recv()
            .unwrap_or_else(|_| Err(backend("the PipeWire thread ended without answering")));
        self.running = Some(Running {
            quit,
            renegotiate,
            stream_thread,
            portal_stop,
            portal_thread,
            mailbox,
            diag,
            started: Instant::now(),
            delivered: false,
            quiet_source_noted: false,
        });
        if let Err(err) = ready {
            self.stop();
            return Err(err);
        }
        Ok(())
    }

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError> {
        let running = self.running()?;
        let frame = running
            .mailbox
            .take(None)?
            .ok_or_else(|| backend("the capture ended"))?;
        running.delivered = true;
        Ok(frame)
    }

    fn next_frame_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<CapturedFrame>, CaptureError> {
        let running = self.running()?;
        let frame = running.mailbox.take(Some(timeout))?;
        if frame.is_some() {
            running.delivered = true;
        } else if let Some(err) = running.first_frame_watchdog() {
            return Err(err);
        }
        Ok(frame)
    }

    fn take_cursor(&mut self) -> Option<CursorUpdate> {
        self.running.as_ref()?.mailbox.take_cursor()
    }

    fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            let _ = running.quit.send(());
            let _ = running.stream_thread.join();
            let _ = running.portal_stop.send(());
            let _ = running.portal_thread.join();
        }
    }

    fn set_gpu_frames(&mut self, frames: GpuFrames) -> GpuFrames {
        let wanted = match frames {
            GpuFrames::DmaBuf { modifiers } if !modifiers.is_empty() && !zero_copy_disabled() => {
                GpuFrames::DmaBuf { modifiers }
            }
            _ => GpuFrames::Off,
        };
        if let Some(running) = &self.running
            && matches!(self.gpu, GpuFrames::DmaBuf { .. })
            && wanted == GpuFrames::Off
        {
            running.mailbox.request_shm();
            if running.renegotiate.send(()).is_err() {
                tracing::warn!(
                    "PipeWire: the stream no longer answers; shared memory waits for the next capture"
                );
            }
        }
        self.gpu = wanted;
        self.gpu.clone()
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
