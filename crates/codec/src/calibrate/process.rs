use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use super::{CachedChoice, CalibrationKey};
use crate::{Backend, Capabilities, DecoderBackend};

const NO_VULKAN: &str = "no-vulkan";

static ADAPTER: OnceLock<String> = OnceLock::new();

pub fn adapter_identity() -> String {
    ADAPTER
        .get_or_init(|| {
            let caps = Capabilities::probe();
            let vulkan_usable = caps
                .encoders
                .iter()
                .any(|(_, backend)| *backend == Backend::VulkanVideo)
                || caps
                    .decoders
                    .iter()
                    .any(|(_, backend)| *backend == DecoderBackend::Vulkan);
            if !vulkan_usable {
                return NO_VULKAN.to_owned();
            }
            #[cfg(feature = "ffmpeg")]
            {
                crate::ffmpeg::vulkan::adapter_identity().unwrap_or_else(|| NO_VULKAN.to_owned())
            }
            #[cfg(not(feature = "ffmpeg"))]
            {
                NO_VULKAN.to_owned()
            }
        })
        .clone()
}

fn process_cache() -> MutexGuard<'static, Vec<CachedChoice>> {
    static CACHE: OnceLock<Mutex<Vec<CachedChoice>>> = OnceLock::new();
    CACHE
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn remember(choice: &CachedChoice) {
    let mut cache = process_cache();
    cache.retain(|entry| entry.key != choice.key);
    cache.push(choice.clone());
}

pub(crate) fn remembered(key: &CalibrationKey) -> Option<CachedChoice> {
    process_cache()
        .iter()
        .find(|entry| entry.key == *key)
        .cloned()
}

pub(crate) fn remembered_all() -> Vec<CachedChoice> {
    process_cache().clone()
}

pub(crate) fn forget_remembered(key: &CalibrationKey) {
    process_cache().retain(|entry| entry.key != *key);
}
