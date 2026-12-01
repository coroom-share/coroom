mod check;
mod decode;
mod encode;
mod pattern;
mod run;
#[cfg(test)]
mod tests;

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::{Backend, Codec, DecoderBackend};

pub(super) use encode::open_and_encode;
pub(crate) use pattern::test_pattern;
pub(crate) use run::probe;

pub(crate) const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) const ENCODE_SIDE: u32 = 256;

pub(crate) const SAMPLE_SIDE: u32 = 128;

const ENCODE_ATTEMPTS: u64 = 8;

pub(crate) const CHECK_FRAMES: u64 = 300;

const SAMPLE_FRAMES: u64 = 30;

const SAMPLES_444: [(Codec, &[u8]); 2] = [
    (Codec::Hevc, include_bytes!("samples/hevc-444.bin")),
    (Codec::Av1, include_bytes!("samples/av1-444.bin")),
];

pub(crate) const MIN_PSNR_DB: f64 = 25.0;

const CHECK_TIMEOUT: Duration = Duration::from_secs(20);

const CHECK_BUDGET: Duration = Duration::from_secs(17);

#[derive(Debug, Default)]
pub(crate) struct Probed {
    pub(crate) encoders: Vec<(Codec, Backend)>,
    pub(crate) decoders: Vec<(Codec, DecoderBackend)>,
    pub(crate) rejected: Vec<String>,
    pub(crate) unavailable: Vec<String>,
    pub(crate) decoders_444: Vec<(Codec, DecoderBackend)>,
}

pub(crate) fn worst_case() -> Duration {
    let child = super::probe_child::CHILD_TIMEOUT;
    let combinations = |backends: usize, codecs: usize| (backends * codecs) as u32;
    let encoders = combinations(platform_encoders().len(), Codec::PREFERENCE.len());
    let decoders = combinations(platform_decoders().len(), Codec::PREFERENCE.len());
    let decoders_444 = combinations(platform_decoders().len(), SAMPLES_444.len());
    (child + PROBE_TIMEOUT + CHECK_TIMEOUT) * encoders
        + PROBE_TIMEOUT * 2
        + (child + PROBE_TIMEOUT) * (decoders + decoders_444)
}

fn platform_encoders() -> Vec<Backend> {
    Backend::ALL
        .into_iter()
        .filter(|backend| cfg!(target_os = "linux") || *backend != Backend::Vaapi)
        .collect()
}

fn platform_decoders() -> Vec<DecoderBackend> {
    DecoderBackend::ALL
        .into_iter()
        .filter(|backend| match backend {
            DecoderBackend::D3D11va | DecoderBackend::D3D12va => cfg!(target_os = "windows"),
            DecoderBackend::Vaapi => cfg!(target_os = "linux"),
            DecoderBackend::MediaCodec => false,
            _ => true,
        })
        .collect()
}

fn with_timeout<T: Send + 'static>(
    name: &str,
    job: impl FnOnce() -> Option<T> + Send + 'static,
) -> Option<T> {
    with_timeout_of(PROBE_TIMEOUT, name, job)
}

fn with_timeout_of<T: Send + 'static>(
    timeout: Duration,
    name: &str,
    job: impl FnOnce() -> Option<T> + Send + 'static,
) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name(format!("probe-{name}"))
        .spawn(move || {
            let _ = tx.send(job());
        })
        .ok()?;
    rx.recv_timeout(timeout).ok().flatten()
}
