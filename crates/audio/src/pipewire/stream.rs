use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use pipewire as pw;
use pw::spa;
use pw::spa::param::audio::{AudioFormat as SpaAudioFormat, AudioInfoRaw};

use crate::platform::ring::{Pull, Shared};
use crate::{AudioError, AudioFormat, SAMPLE_RATE_HZ};

pub(super) fn backend(what: impl std::fmt::Display) -> AudioError {
    AudioError::Backend(format!("PipeWire: {what}"))
}

pub(super) fn no_daemon(err: impl std::fmt::Display) -> AudioError {
    AudioError::Unsupported(format!(
        "could not connect to PipeWire ({err}); is the PipeWire server running?"
    ))
}

pub(super) fn valid_name(name: &str) -> Result<&str, AudioError> {
    if name.is_empty() || name.contains('\0') {
        Err(AudioError::NoSuchDevice(name.to_owned()))
    } else {
        Ok(name)
    }
}

#[derive(Debug, Clone)]
pub(super) enum Kind {
    Capture {
        capture_sink: bool,
        role: &'static str,
    },
    Playback,
}

pub(super) struct Running {
    pub(super) quit: pw::channel::Sender<()>,
    pub(super) thread: Option<JoinHandle<()>>,
}

impl Running {
    pub(super) fn stop(&mut self) {
        let _ = self.quit.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) struct StreamData {
    pub(super) shared: Arc<Shared>,
    pub(super) kind: Kind,
    pub(super) format: AudioFormat,
    pub(super) channels: usize,
    pub(super) info: AudioInfoRaw,
    pub(super) scratch: [i16; crate::MAX_FRAME_SAMPLES],
    pub(super) pull: Option<Pull>,
}

pub(super) fn format_param(format: AudioFormat) -> Result<Vec<u8>, AudioError> {
    let mut info = AudioInfoRaw::new();
    info.set_format(SpaAudioFormat::S16LE);
    info.set_rate(SAMPLE_RATE_HZ);
    info.set_channels(u32::from(format.channels));
    let mut position = [0; spa::param::audio::MAX_CHANNELS];
    if format.channels >= 2 {
        position[0] = spa::sys::SPA_AUDIO_CHANNEL_FL;
        position[1] = spa::sys::SPA_AUDIO_CHANNEL_FR;
    } else {
        position[0] = spa::sys::SPA_AUDIO_CHANNEL_MONO;
    }
    info.set_position(position);
    let object = spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamFormat.as_raw(),
        id: spa::param::ParamType::EnumFormat.as_raw(),
        properties: info.into(),
    };
    spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(object),
    )
    .map(|(cursor, _)| cursor.into_inner())
    .map_err(|err| backend(format!("could not serialize the format: {err:?}")))
}

#[allow(unsafe_code)]
pub(super) fn cycle_timing(stream: &pw::stream::Stream) -> Option<(Duration, Duration)> {
    let time = stream.time().ok()?;
    let rate = time.rate();
    let computed = u64::try_from(time.now()).ok().filter(|ns| *ns > 0)?;
    if rate.denom == 0 {
        return None;
    }
    let nsec = unsafe { pw::sys::pw_stream_get_nsec(stream.as_raw_ptr()) };
    let age = Duration::from_nanos(nsec.saturating_sub(computed));
    let ticks = u64::try_from(time.delay()).unwrap_or(0);
    let delay = Duration::from_nanos(
        ticks.saturating_mul(1_000_000_000) * u64::from(rate.num) / u64::from(rate.denom),
    );
    Some((age, delay))
}
