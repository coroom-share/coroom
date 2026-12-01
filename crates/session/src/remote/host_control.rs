use std::fmt;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{SendError, sync_channel};
use std::time::Duration;

use coroom_audio::apps::AppFilter;
use coroom_capture::{CaptureError, CaptureTarget, Capturer};
use coroom_codec::EncoderSet;
use coroom_input::inject::EisProvider;
use crossbeam_channel as channel;
use tokio::sync::mpsc;

use super::{Command, Core, SOURCE_START_DEADLINE, VideoChange, input, lock};
use crate::SessionError;

#[derive(Debug)]
pub struct MoveWaiter(pub(super) channel::Receiver<()>);

impl MoveWaiter {
    pub fn wait(&self, limit: Duration) -> bool {
        match self.0.recv_timeout(limit) {
            Ok(()) | Err(channel::RecvTimeoutError::Disconnected) => true,
            Err(channel::RecvTimeoutError::Timeout) => false,
        }
    }
}

#[derive(Clone)]
pub struct HostControl {
    pub(super) core: Arc<Core>,
    pub(super) commands: mpsc::UnboundedSender<Command>,
}

impl fmt::Debug for HostControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostControl").finish_non_exhaustive()
    }
}

fn start_with_deadline(
    mut capturer: Box<dyn Capturer>,
    target: CaptureTarget,
) -> Result<Box<dyn Capturer>, CaptureError> {
    if capturer.start_may_wait_for_user() {
        capturer.start(&target)?;
        return Ok(capturer);
    }
    let (done, started) = sync_channel(1);
    std::thread::Builder::new()
        .name("capture-start".into())
        .spawn(move || {
            let result = capturer.start(&target);
            if let Err(SendError((_, mut late))) = done.send((result, capturer)) {
                late.stop();
            }
        })
        .map_err(|err| CaptureError::Backend(format!("start thread: {err}")))?;
    match started.recv_timeout(SOURCE_START_DEADLINE) {
        Ok((Ok(()), capturer)) => Ok(capturer),
        Ok((Err(err), _)) => Err(err),
        Err(_) => {
            let secs = SOURCE_START_DEADLINE.as_secs();
            tracing::warn!("the new source did not start within {secs} s");
            Err(CaptureError::Backend(format!(
                "the new source does not start within {secs} s; try another one (a game in \
                 exclusive fullscreen cannot be captured: switch it to borderless windowed)"
            )))
        }
    }
}

impl HostControl {
    pub fn switch_capture(
        &self,
        mut capturer: Box<dyn Capturer>,
        eis: Option<EisProvider>,
    ) -> Result<(), SessionError> {
        let setup = lock(&self.core.capture_setup).clone();
        let Some((gpu, options)) = setup else {
            return Err(SessionError::Network("the session is not running".into()));
        };
        let gpu = self.core.shared.latest_capture_gpu_frames().unwrap_or(gpu);
        let ended = || SessionError::Network("the session ended".into());
        if self.core.ended() {
            return Err(ended());
        }
        let capture = |err: CaptureError| SessionError::Media(format!("capture: {err}"));
        let target = capturer
            .targets()
            .map_err(capture)?
            .into_iter()
            .next()
            .ok_or_else(|| SessionError::Media("capture: nothing to capture".into()))?;
        capturer.set_gpu_frames(gpu);
        capturer.set_options(options);
        let mut capturer = start_with_deadline(capturer, target).map_err(capture)?;
        if self.core.ended() {
            capturer.stop();
            return Err(ended());
        }
        self.core.shared.next_capturer.put(capturer);
        if let (Some(eis), Some(input)) = (eis, lock(&self.core.host_input).as_ref()) {
            input.job(input::Job::Eis(eis));
        }
        Ok(())
    }

    pub fn set_app_audio(&self, filter: AppFilter) -> Result<(), SessionError> {
        if !self.core.game_audio.load(Ordering::Acquire) {
            return Err(SessionError::Media(
                "the room was opened without game audio".into(),
            ));
        }
        *lock(&self.core.game_filter) = Some(filter);
        Ok(())
    }

    pub fn set_video(&self, change: VideoChange) -> Result<(), SessionError> {
        if change.encoders.as_ref().is_some_and(EncoderSet::is_empty) {
            return Err(SessionError::Media(
                "no encoder available with the given options".into(),
            ));
        }
        change.validate().map_err(SessionError::Media)?;
        self.commands
            .send(Command::Video(change.normalized()))
            .map_err(|_| SessionError::Network("the session ended".into()))
    }
}
