use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use pipewire as pw;
use pw::spa::param::video::VideoInfoRaw;

use super::backend;
use super::buffer::{BufferPtr, LiveBuffers};
use super::diag::{StreamDiag, data_type_name};
use crate::mailbox::Mailbox;
use crate::{CaptureError, CaptureOptions, CursorShape, FramePacer, GpuFrames};

pub(super) struct StreamState {
    pub(super) format: VideoInfoRaw,
    pub(super) dmabuf: bool,
    pub(super) offered: Vec<u64>,
    pub(super) options: CaptureOptions,
    pub(super) diag: Arc<StreamDiag>,
    pub(super) next_id: u64,
    pub(super) mailbox: Arc<Mailbox>,
    pub(super) cursor_shape: Option<Arc<CursorShape>>,
    pub(super) cursor_hidden: bool,
    pub(super) cursor_at: Option<(i32, i32)>,
    pub(super) release: pw::channel::Sender<BufferPtr>,
    live: LiveBuffers,
    next_buffer: u64,
    pub(super) pacer: FramePacer,
    pub(super) compositor_pts: Option<bool>,
    pub(super) epoch: Instant,
}

impl StreamState {
    pub(super) fn new(
        (gpu, options): (&GpuFrames, CaptureOptions),
        mailbox: Arc<Mailbox>,
        diag: Arc<StreamDiag>,
        release: pw::channel::Sender<BufferPtr>,
        live: LiveBuffers,
    ) -> Self {
        Self {
            format: VideoInfoRaw::default(),
            dmabuf: false,
            offered: match gpu {
                GpuFrames::DmaBuf { modifiers } => modifiers.clone(),
                _ => Vec::new(),
            },
            options,
            diag,
            next_id: 0,
            mailbox,
            cursor_shape: None,
            cursor_hidden: false,
            cursor_at: None,
            release,
            live,
            next_buffer: 1,
            pacer: FramePacer::new(options.max_fps),
            compositor_pts: None,
            epoch: Instant::now(),
        }
    }
}

pub(super) fn state_changed(
    _: &pw::stream::Stream,
    state: &mut StreamState,
    old: pw::stream::StreamState,
    new: pw::stream::StreamState,
) {
    tracing::info!(?old, ?new, "PipeWire: stream state");
    state.diag.set_state(&format!("{new:?}"));
    match new {
        pw::stream::StreamState::Streaming => state.diag.streaming.store(true, Ordering::Relaxed),
        pw::stream::StreamState::Error(message) => {
            state.mailbox.fail(backend(format!("PipeWire: {message}")));
        }
        pw::stream::StreamState::Unconnected => state.mailbox.fail(CaptureError::TargetLost),
        _ => {}
    }
}

pub(super) fn add_buffer(
    _: &pw::stream::Stream,
    state: &mut StreamState,
    buffer: *mut pw::sys::pw_buffer,
) {
    let count = state.diag.buffers.fetch_add(1, Ordering::Relaxed) + 1;
    let id = state.next_buffer;
    state.next_buffer += 1;
    unsafe { (*buffer).user_data = id as *mut std::ffi::c_void };
    state
        .live
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(buffer as usize, id);
    let kind = unsafe {
        let spa_buffer = (*buffer).buffer;
        if spa_buffer.is_null() || (*spa_buffer).n_datas == 0 {
            None
        } else {
            Some((*(*spa_buffer).datas).type_)
        }
    };
    tracing::info!(
        count,
        memory = kind.map_or("unknown", data_type_name),
        "PipeWire: buffer added"
    );
}

pub(super) fn remove_buffer(
    _: &pw::stream::Stream,
    state: &mut StreamState,
    buffer: *mut pw::sys::pw_buffer,
) {
    state
        .live
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&(buffer as usize));
    let left = state.diag.buffers.load(Ordering::Relaxed).saturating_sub(1);
    state.diag.buffers.store(left, Ordering::Relaxed);
    tracing::info!(left, "PipeWire: buffer removed");
}
