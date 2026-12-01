use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use pipewire::spa;
use pipewire::spa::param::video::VideoInfoRaw;

#[derive(Default)]
pub(super) struct StreamDiag {
    state: Mutex<String>,
    format: Mutex<String>,
    pub(super) buffers: AtomicU32,
    pub(super) frames: AtomicU64,
    pub(super) streaming: AtomicBool,
}

impl StreamDiag {
    pub(super) fn set_state(&self, state: &str) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state.to_owned();
    }

    pub(super) fn set_format(&self, format: String) {
        *self.format.lock().unwrap_or_else(PoisonError::into_inner) = format;
    }

    pub(super) fn summary(&self) -> String {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let format = self.format.lock().unwrap_or_else(PoisonError::into_inner);
        format!(
            "stream state: {}; negotiated format: {}; buffers added: {}",
            if state.is_empty() {
                "unchanged (the compositor did not connect the node)"
            } else {
                state.as_str()
            },
            if format.is_empty() {
                "none (the compositor did not answer the format)"
            } else {
                format.as_str()
            },
            self.buffers.load(Ordering::Relaxed)
        )
    }
}

pub(super) fn describe_format(info: &VideoInfoRaw, dmabuf: bool) -> String {
    let size = info.size();
    let memory = if dmabuf {
        format!("DMA-BUF (modifier {:#x})", info.modifier())
    } else {
        "shared memory".to_owned()
    };
    format!(
        "{:?} {}×{}, {memory}",
        info.format(),
        size.width,
        size.height
    )
}

pub(super) fn data_type_name(kind: u32) -> &'static str {
    match kind {
        spa::sys::SPA_DATA_MemPtr => "MemPtr",
        spa::sys::SPA_DATA_MemFd => "MemFd",
        spa::sys::SPA_DATA_DmaBuf => "DmaBuf",
        _ => "other",
    }
}
