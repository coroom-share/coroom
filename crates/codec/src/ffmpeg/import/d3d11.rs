use rsmpeg::avutil::{AVFrame, AVHWDeviceContext, AVHWFramesContext};
use rsmpeg::ffi;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, ID3D11Device,
    ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
};
use windows::core::Interface;

use crate::ffmpeg::hw::{AVD3D11VADeviceContext, AVD3D11VAFramesContext};
use crate::gpu::D3D11Image;

const POOL_SIZE: i32 = 8;

pub(super) struct Device {
    context: AVHWDeviceContext,
    device: ID3D11Device,
}

impl Device {
    pub(super) fn new(device: &ID3D11Device) -> Result<Self, String> {
        let multithread: ID3D11Multithread = device
            .cast()
            .map_err(|err| format!("ID3D11Multithread: {err}"))?;
        let _ = unsafe { multithread.SetMultithreadProtected(true) };
        let mut context = AVHWDeviceContext::alloc(ffi::AV_HWDEVICE_TYPE_D3D11VA);
        unsafe {
            let ctx = (*context.as_ptr()).data.cast::<ffi::AVHWDeviceContext>();
            let hw = (*ctx).hwctx.cast::<AVD3D11VADeviceContext>();
            (*hw).device = device.clone().into_raw();
        }
        context.init().map_err(|err| {
            format!(
                "FFmpeg rejected the capture D3D11 device: {}",
                crate::ffmpeg::describe(&err)
            )
        })?;
        Ok(Self {
            context,
            device: device.clone(),
        })
    }

    pub(super) fn context(&self) -> &AVHWDeviceContext {
        &self.context
    }

    pub(super) fn pool(&self, size: (u32, u32)) -> Result<AVHWFramesContext, String> {
        let mut pool = self.context.hwframe_ctx_alloc();
        {
            let data = pool.data();
            data.format = ffi::AV_PIX_FMT_D3D11;
            data.sw_format = ffi::AV_PIX_FMT_BGRA;
            data.width = i32::try_from(size.0).unwrap_or(i32::MAX);
            data.height = i32::try_from(size.1).unwrap_or(i32::MAX);
            data.initial_pool_size = POOL_SIZE;
            unsafe {
                let hw = data.hwctx.cast::<AVD3D11VAFramesContext>();
                (*hw).bind_flags =
                    (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32;
            }
        }
        pool.init()
            .map_err(|err| format!("encoder D3D11 pool: {}", crate::ffmpeg::describe(&err)))?;
        Ok(pool)
    }

    pub(super) fn copy_into_pool(
        &self,
        pool: &mut AVHWFramesContext,
        image: &D3D11Image,
    ) -> Result<AVFrame, String> {
        if image.device.as_raw() != self.device.as_raw() {
            return Err("the texture belongs to another D3D11 device".to_owned());
        }
        let mut frame = AVFrame::new();
        pool.get_buffer(&mut frame)
            .map_err(|err| format!("pool texture: {}", crate::ffmpeg::describe(&err)))?;
        let source_box = D3D11_BOX {
            left: 0,
            top: 0,
            front: 0,
            right: image.width,
            bottom: image.height,
            back: 1,
        };
        unsafe {
            let raw = frame.as_mut_ptr();
            let texture_ptr = (*raw).data[0].cast::<std::ffi::c_void>();
            let index = (*raw).data[1] as usize as u32;
            let Some(destination) = ID3D11Texture2D::from_raw_borrowed(&texture_ptr) else {
                return Err("null pool texture".to_owned());
            };
            let ctx = (*self.context.as_ptr())
                .data
                .cast::<ffi::AVHWDeviceContext>();
            let hw = (*ctx).hwctx.cast::<AVD3D11VADeviceContext>();
            let immediate_ptr = (*hw).device_context;
            let Some(immediate) = ID3D11DeviceContext::from_raw_borrowed(&immediate_ptr) else {
                return Err("no D3D11 immediate context".to_owned());
            };
            if let Some(lock) = (*hw).lock {
                lock((*hw).lock_ctx);
            }
            immediate.CopySubresourceRegion(
                destination,
                index,
                0,
                0,
                0,
                &image.texture,
                image.subresource,
                Some(std::ptr::from_ref(&source_box)),
            );
            if let Some(unlock) = (*hw).unlock {
                unlock((*hw).lock_ctx);
            }
        }
        Ok(frame)
    }
}
