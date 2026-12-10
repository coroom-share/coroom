#[cfg(feature = "noise-model")]
mod backend;
#[cfg(feature = "noise-model")]
mod engine;
#[cfg(feature = "noise-model")]
mod model;
#[cfg(all(test, feature = "noise-model"))]
mod signals;
#[cfg(feature = "noise-model")]
mod stft;
#[cfg(not(feature = "noise-model"))]
mod stub;
#[cfg(all(test, feature = "noise-model"))]
mod tests;

#[cfg(feature = "noise-model")]
pub(super) use engine::Denoiser;
#[cfg(not(feature = "noise-model"))]
pub(super) use stub::Denoiser;

pub(crate) const ENABLED: bool = cfg!(feature = "noise-model");
