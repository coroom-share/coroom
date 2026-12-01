use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow};
use windows::core::{IInspectable, Ref};

use super::{Running, WgcCapturer};
use crate::mailbox::Mailbox;
use crate::wgc::area::{ACTIVE, GENERATION, Source};
use crate::wgc::copier::FrameCopier;
use crate::wgc::device::{shared_device, winrt_device};
use crate::wgc::monitors::list_monitors;
use crate::wgc::sample::Watch;
use crate::wgc::{BUFFERS, GPU_BUFFERS, backend, hwnd};
use crate::{CaptureError, FramePacer};

fn interop() -> Result<IGraphicsCaptureItemInterop, CaptureError> {
    windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
        .map_err(|err| backend("IGraphicsCaptureItemInterop", err))
}

impl WgcCapturer {
    pub(super) fn start_monitor(
        &mut self,
        id: u64,
        window: Option<u64>,
    ) -> Result<(), CaptureError> {
        let monitors = list_monitors()?;
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.handle.0 as usize as u64 == id)
            .or_else(|| monitors.first())
            .ok_or(CaptureError::TargetLost)?
            .clone();
        let interop = interop()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(monitor.handle) }
            .map_err(|err| backend("CreateForMonitor", err))?;
        let source = Source::Monitor(monitor.handle.0 as usize as u64);
        self.begin(item, source, window, false)
    }

    pub(super) fn start_window(&mut self, id: u64) -> Result<(), CaptureError> {
        let window = hwnd(id);
        if id == 0 || !unsafe { IsWindow(Some(window)) }.as_bool() {
            return Err(CaptureError::TargetLost);
        }
        let interop = interop()?;
        let item: GraphicsCaptureItem =
            unsafe { interop.CreateForWindow(window) }.map_err(|err| {
                if unsafe { IsWindow(Some(window)) }.as_bool() {
                    backend("CreateForWindow", err)
                } else {
                    CaptureError::TargetLost
                }
            })?;
        let minimized = unsafe { IsIconic(window) }.as_bool();
        tracing::info!(
            window = %item.DisplayName().unwrap_or_default(),
            size = ?item.Size().map(|size| (size.Width, size.Height)).ok(),
            minimized,
            "WGC: window capture"
        );
        self.begin(item, Source::Window(id), Some(id), true)
    }

    fn begin(
        &mut self,
        item: GraphicsCaptureItem,
        source: Source,
        window: Option<u64>,
        watch: bool,
    ) -> Result<(), CaptureError> {
        tracing::info!(?source, "WGC: starting the capture");
        let (device, context) = shared_device()?;
        let d3d_device = winrt_device(&device)?;
        let size = item
            .Size()
            .map_err(|err| backend("GraphicsCaptureItem", err))?;
        let hdr = self.options.hdr;
        let gpu = self.gpu && !hdr;
        let pixel_format = if hdr {
            DirectXPixelFormat::R16G16B16A16Float
        } else {
            DirectXPixelFormat::B8G8R8A8UIntNormalized
        };
        let buffers = if gpu { GPU_BUFFERS } else { BUFFERS };
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &d3d_device,
            pixel_format,
            buffers,
            size,
        )
        .map_err(|err| backend("CreateFreeThreaded", err))?;
        let session = pool
            .CreateCaptureSession(&item)
            .map_err(|err| backend("CreateCaptureSession", err))?;
        let _ = session.SetIsBorderRequired(false);
        let _ = session.SetIsCursorCaptureEnabled(false);
        let _ = session.SetMinUpdateInterval(TimeSpan { Duration: 10_000 });

        let mailbox = Arc::new(Mailbox::default());
        let watch = watch.then(|| Arc::new(Mutex::new(Watch::default())));
        let copier = Mutex::new(FrameCopier {
            device,
            context,
            staging: None,
            last_signature: None,
            next_id: Arc::clone(&self.next_id),
            source,
            mailbox: Arc::clone(&mailbox),
            pixel_format,
            buffers,
            pool_size: size,
            watch: watch.clone(),
            cursor_shape: None,
            gpu,
            hdr,
            pacer: FramePacer::new(self.options.max_fps),
        });
        let handler = TypedEventHandler::new(
            move |sender: Ref<Direct3D11CaptureFramePool>, _args: Ref<IInspectable>| {
                let Some(pool) = sender.as_ref() else {
                    return Ok(());
                };
                let mut copier = copier.lock().unwrap_or_else(PoisonError::into_inner);
                if let Err(err) = copier.copy(pool) {
                    copier.mailbox.fail(err);
                }
                Ok(())
            },
        );
        let closed_mailbox = Arc::clone(&mailbox);
        let closed = TypedEventHandler::new(
            move |_item: Ref<GraphicsCaptureItem>, _args: Ref<IInspectable>| {
                closed_mailbox.fail(CaptureError::TargetLost);
                Ok(())
            },
        );
        let closed_token = item
            .Closed(&closed)
            .map_err(|err| backend("GraphicsCaptureItem.Closed", err))?;
        let token = match pool.FrameArrived(&handler) {
            Ok(token) => token,
            Err(err) => {
                let _ = item.RemoveClosed(closed_token);
                return Err(backend("FrameArrived", err));
            }
        };
        if let Err(err) = session.StartCapture() {
            let _ = pool.RemoveFrameArrived(token);
            let _ = item.RemoveClosed(closed_token);
            let _ = session.Close();
            let _ = pool.Close();
            return Err(backend("StartCapture", err));
        }
        tracing::info!(?source, "WGC: capture running");
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
        *ACTIVE.lock().unwrap_or_else(PoisonError::into_inner) = Some((generation, source));
        self.running = Some(Running {
            pool,
            session,
            item,
            token,
            closed_token,
            mailbox,
            generation,
            window,
            gpu,
            fullscreen_watch: watch.map(|watch| (Instant::now(), watch)),
        });
        Ok(())
    }
}
