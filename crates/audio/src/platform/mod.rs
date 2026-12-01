use crate::apps::{AppMixSource, PlayingApp};
use crate::{
    AudioError, AudioFormat, AudioSink, AudioSource, DeviceInfo, GameCapture, codec, processing,
};

#[cfg_attr(
    not(any(
        all(target_os = "linux", feature = "pipewire"),
        all(target_os = "windows", feature = "wasapi")
    )),
    allow(dead_code)
)]
pub(crate) mod ring;

#[cfg_attr(
    not(any(
        all(target_os = "linux", feature = "pipewire"),
        all(target_os = "windows", feature = "wasapi")
    )),
    allow(dead_code)
)]
pub(crate) mod group;

#[cfg_attr(not(all(target_os = "windows", feature = "wasapi")), allow(dead_code))]
pub(crate) mod convert;

#[cfg_attr(not(all(target_os = "android", feature = "aaudio")), allow(dead_code))]
pub(crate) mod tuning;

pub(crate) mod apm;
pub(crate) mod dred;
pub(crate) mod realtime;

#[cfg(all(target_os = "linux", feature = "pipewire"))]
mod linux;
#[cfg(all(target_os = "linux", feature = "pipewire"))]
use self::linux as os;

#[cfg(all(target_os = "windows", feature = "wasapi"))]
mod windows;
#[cfg(all(target_os = "windows", feature = "wasapi"))]
use self::windows as os;

#[cfg(all(target_os = "android", feature = "aaudio"))]
mod android;
#[cfg(all(target_os = "android", feature = "aaudio"))]
use self::android as os;

#[cfg(not(any(
    all(target_os = "linux", feature = "pipewire"),
    all(target_os = "windows", feature = "wasapi"),
    all(target_os = "android", feature = "aaudio")
)))]
mod other;
#[cfg(not(any(
    all(target_os = "linux", feature = "pipewire"),
    all(target_os = "windows", feature = "wasapi"),
    all(target_os = "android", feature = "aaudio")
)))]
use self::other as os;

pub fn game_source(spec: &GameCapture) -> Result<Option<Box<dyn AudioSource>>, AudioError> {
    match spec {
        GameCapture::None => Ok(None),
        GameCapture::Apps(filter) => Ok(Some(Box::new(AppMixSource::new(
            os::app_backend()?,
            filter.clone(),
        )))),
        _ => os::game_source(spec).map(Some),
    }
}

pub fn playing_apps() -> Result<Vec<PlayingApp>, AudioError> {
    os::app_backend()?.playing()
}

pub fn mic_source(device: Option<&str>) -> Result<Box<dyn AudioSource>, AudioError> {
    os::mic_source(device)
}

pub fn playback_sink(
    device: Option<&str>,
    format: AudioFormat,
) -> Result<Box<dyn AudioSink>, AudioError> {
    os::playback_sink(device, format)
}

pub fn list_devices() -> Result<Vec<DeviceInfo>, AudioError> {
    os::list_devices()
}

pub fn status() -> Vec<String> {
    let mut lines = os::status();
    if cfg!(target_os = "linux") {
        lines.push(
            "single-application audio: by its PipeWire node (--audio app NAME); per-process \
             loopback is a Windows feature"
                .to_owned(),
        );
    }
    lines.push(format!(
        "codec: Opus (libopus {}), 10 ms frames; {}",
        codec::libopus_version(),
        if codec::dred_available() {
            "DRED available"
        } else {
            "no DRED (in-band FEC)"
        }
    ));
    lines.push(format!("voice processing: {}", processing::backend_label()));
    lines
}
