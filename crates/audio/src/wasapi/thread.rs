use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use wasapi::WasapiError;
use windows::Win32::Media::Audio::AUDCLNT_E_DEVICE_INVALIDATED;

use super::endpoint::{Endpoint, backend};
use super::open::open;
use super::stream::Stream;
use super::watch::Watch;
use crate::platform::ring::{Pull, Shared};
use crate::{AudioError, AudioFormat, Render};

enum Served {
    Stopped,
    Moved,
}

pub(super) fn run(
    endpoint: Endpoint,
    format: AudioFormat,
    shared: Arc<Shared>,
    pull: Option<Render>,
    stop: Arc<AtomicBool>,
    ready: std::sync::mpsc::Sender<Result<(), AudioError>>,
) {
    match crate::realtime::promote_current_thread() {
        Ok(via) => tracing::debug!(via, "wasapi-audio in real time"),
        Err(reason) => tracing::debug!(%reason, "wasapi-audio without real time"),
    }
    let _ = wasapi::initialize_mta();
    let mut opened = match open(&endpoint, format) {
        Ok(opened) => opened,
        Err(err) => {
            shared.fail(err.clone());
            let _ = ready.send(Err(err));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut watch = opened.follows.clone().and_then(Watch::start);
    let mut pull = pull.map(Pull::new);
    loop {
        let stream = Stream::new(opened, format);
        match serve(stream, &shared, &mut pull, &stop, watch.as_mut()) {
            Ok(Served::Stopped) => return,
            Ok(Served::Moved) => {}
            Err(err) => return shared.fail(backend(err)),
        }
        opened = match open(&endpoint, format) {
            Ok(opened) => opened,
            Err(err) => return shared.fail(err),
        };
        tracing::info!(?endpoint, "audio moved to the new default device");
        if let Some(watch) = watch.as_mut() {
            watch.opened(opened.follows.clone().and_then(|(_, device)| device));
        }
    }
}

fn serve(
    mut stream: Stream,
    shared: &Shared,
    pull: &mut Option<Pull>,
    stop: &AtomicBool,
    mut watch: Option<&mut Watch>,
) -> Result<Served, WasapiError> {
    let mut lost = false;
    while !stop.load(Ordering::Acquire) {
        let event = stream.handle.wait_for_event(100).is_ok();
        if watch.as_deref_mut().is_some_and(Watch::due) {
            let _ = stream.client.stop_stream();
            return Ok(Served::Moved);
        }
        if lost {
            continue;
        }
        match (stream.step(event, shared, pull), watch.as_deref_mut()) {
            (Ok(()), _) => {}
            (Err(err), Some(watch)) if invalidated(&err) => {
                tracing::info!("the audio device is gone; reopening on the default");
                watch.lost();
                lost = true;
            }
            (Err(err), _) => return Err(err),
        }
    }
    let _ = stream.client.stop_stream();
    Ok(Served::Stopped)
}

fn invalidated(err: &WasapiError) -> bool {
    matches!(err, WasapiError::Windows(err) if err.code() == AUDCLNT_E_DEVICE_INVALIDATED)
}
