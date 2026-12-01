use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pipewire as pw;
use pw::spa;
use pw::spa::buffer::Data;
use pw::spa::buffer::meta::MetaCursor;

pub(super) struct BufferPtr {
    pub(super) raw: *mut pw::sys::pw_buffer,
    pub(super) id: u64,
}

pub(super) type LiveBuffers = Arc<Mutex<HashMap<usize, u64>>>;

unsafe impl Send for BufferPtr {}
unsafe impl Sync for BufferPtr {}

pub(super) struct BufferRelease {
    buffer: Option<BufferPtr>,
    release: pw::channel::Sender<BufferPtr>,
}

impl Drop for BufferRelease {
    fn drop(&mut self) {
        if let Some(buffer) = self.buffer.take() {
            let _ = self.release.send(buffer);
        }
    }
}

pub(super) struct Dequeued {
    raw: *mut pw::sys::pw_buffer,
    id: u64,
    release: Option<pw::channel::Sender<BufferPtr>>,
}

impl Dequeued {
    pub(super) fn next(
        stream: &pw::stream::Stream,
        release: &pw::channel::Sender<BufferPtr>,
    ) -> Option<Self> {
        let raw = unsafe { stream.dequeue_raw_buffer() };
        if raw.is_null() {
            return None;
        }
        let id = unsafe { (*raw).user_data } as u64;
        Some(Self {
            raw,
            id,
            release: Some(release.clone()),
        })
    }

    fn spa_buffer(&self) -> *mut spa::sys::spa_buffer {
        unsafe { (*self.raw).buffer }
    }

    pub(super) fn datas(&self) -> &[Data] {
        let buffer = self.spa_buffer();
        unsafe {
            if buffer.is_null() || (*buffer).datas.is_null() || (*buffer).n_datas == 0 {
                return &[];
            }
            std::slice::from_raw_parts((*buffer).datas as *const Data, (*buffer).n_datas as usize)
        }
    }

    pub(super) fn pts(&self) -> Option<Duration> {
        let buffer = self.spa_buffer();
        if buffer.is_null() {
            return None;
        }
        let pts = unsafe {
            let header = spa::sys::spa_buffer_find_meta_data(
                buffer,
                spa::sys::SPA_META_Header,
                std::mem::size_of::<spa::sys::spa_meta_header>(),
            ) as *const spa::sys::spa_meta_header;
            header.as_ref()?.pts
        };
        u64::try_from(pts)
            .ok()
            .filter(|&pts| pts > 0)
            .map(Duration::from_nanos)
    }

    pub(super) fn cursor(&self) -> Option<&MetaCursor> {
        let buffer = self.spa_buffer();
        if buffer.is_null() {
            return None;
        }
        unsafe {
            let meta = spa::sys::spa_buffer_find_meta_data(
                buffer,
                spa::sys::SPA_META_Cursor,
                std::mem::size_of::<spa::sys::spa_meta_cursor>(),
            ) as *const MetaCursor;
            meta.as_ref()
        }
    }

    pub(super) fn retain(mut self) -> Option<BufferRelease> {
        let release = self.release.take()?;
        Some(BufferRelease {
            buffer: Some(BufferPtr {
                raw: self.raw,
                id: self.id,
            }),
            release,
        })
    }
}

impl Drop for Dequeued {
    fn drop(&mut self) {
        if let Some(release) = self.release.take() {
            let _ = release.send(BufferPtr {
                raw: self.raw,
                id: self.id,
            });
        }
    }
}
