use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows::Graphics::Capture::Direct3D11CaptureFramePool;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
use windows::core::Interface;

use super::area::Source;
use super::backend;
use super::clock::instant_from_qpc;
use super::cursor::{cursor_shape, cursor_state};
use super::device::winrt_device;
use super::sample::Watch;
use crate::mailbox::Mailbox;
use crate::{
    CaptureError, CapturedFrame, CursorShape, CursorState, D3D11Frame, FramePacer, FramePixels,
    Release, counters,
};

mod cpu;

pub(super) struct FrameCopier {
    pub(super) device: ID3D11Device,
    pub(super) context: ID3D11DeviceContext,
    pub(super) staging: Option<(ID3D11Texture2D, u32, u32)>,
    pub(super) next_id: Arc<AtomicU64>,
    pub(super) source: Source,
    pub(super) mailbox: Arc<Mailbox>,
    pub(super) pixel_format: DirectXPixelFormat,
    pub(super) buffers: i32,
    pub(super) pool_size: SizeInt32,
    pub(super) watch: Option<Arc<Mutex<Watch>>>,
    pub(super) cursor_shape: Option<Arc<CursorShape>>,
    pub(super) gpu: bool,
    pub(super) hdr: bool,
    pub(super) pacer: FramePacer,
    pub(super) last_signature: Option<u64>,
}

impl FrameCopier {
    fn cursor(&mut self) -> Option<CursorState> {
        let origin = self
            .source
            .area()
            .map_or((0, 0), |area| (area.left, area.top));
        let (state, handle) = cursor_state(origin)?;
        let stale = self
            .cursor_shape
            .as_ref()
            .is_none_or(|shape| shape.shape_id != state.shape_id);
        if stale && !handle.is_invalid() {
            self.cursor_shape = cursor_shape(handle, state.shape_id).map(Arc::new);
        }
        Some(state)
    }

    pub(super) fn copy(&mut self, pool: &Direct3D11CaptureFramePool) -> Result<(), CaptureError> {
        let frame = pool
            .TryGetNextFrame()
            .map_err(|err| backend("TryGetNextFrame", err))?;
        counters::record_arrived();
        let arrived = Instant::now();
        let relative = frame
            .SystemRelativeTime()
            .ok()
            .and_then(|time| u64::try_from(time.Duration).ok())
            .map(|ticks| Duration::from_nanos(ticks.saturating_mul(100)));
        if let Some(fps) = self.mailbox.take_max_fps() {
            self.pacer = FramePacer::new(fps);
        }
        if let Some(relative) = relative
            && !self.pacer.accept(relative)
        {
            counters::record_paced_out();
            let _ = frame.Close();
            return Ok(());
        }
        let captured_at = relative
            .and_then(|relative| instant_from_qpc(relative, arrived))
            .unwrap_or(arrived);
        let cursor = self.cursor();
        let content = frame
            .ContentSize()
            .map_err(|err| backend("ContentSize", err))?;
        let access: IDirect3DDxgiInterfaceAccess = frame
            .Surface()
            .and_then(|surface| surface.cast())
            .map_err(|err| backend("IDirect3DDxgiInterfaceAccess", err))?;
        let texture: ID3D11Texture2D =
            unsafe { access.GetInterface() }.map_err(|err| backend("ID3D11Texture2D", err))?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        let width = desc.Width.min(u32::try_from(content.Width).unwrap_or(0));
        let height = desc.Height.min(u32::try_from(content.Height).unwrap_or(0));
        if content.Width > 0
            && content.Height > 0
            && (content.Width, content.Height) != (self.pool_size.Width, self.pool_size.Height)
        {
            let device = winrt_device(&self.device)?;
            pool.Recreate(&device, self.pixel_format, self.buffers, content)
                .map_err(|err| backend("Recreate", err))?;
            self.pool_size = content;
        }
        if width == 0 || height == 0 {
            return Ok(());
        }
        let (pixels, cpu_copies) = if self.gpu && !self.mailbox.shm_only() {
            if let Some(watch) = &self.watch {
                watch.lock().unwrap_or_else(PoisonError::into_inner).frames += 1;
            }
            let release: Release = Arc::new(frame);
            let texture = D3D11Frame {
                texture,
                subresource: 0,
                device: self.device.clone(),
                release: Some(release),
            };
            (FramePixels::D3D11(Arc::new(texture)), 0)
        } else {
            (self.read_cpu(frame, &texture, &desc, width, height)?, 1)
        };
        let frame_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.mailbox.put(CapturedFrame {
            frame_id,
            width,
            height,
            captured_at,
            cursor,
            cursor_shape: self.cursor_shape.clone(),
            pixels,
            cpu_copies,
        });
        Ok(())
    }
}
