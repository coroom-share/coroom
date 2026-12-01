use std::sync::PoisonError;

use windows::Graphics::Capture::Direct3D11CaptureFrame;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_STAGING, ID3D11Texture2D,
};

use super::FrameCopier;
use crate::wgc::backend;
use crate::wgc::sample::{has_content, signature};
use crate::{CaptureError, FramePixels, counters, pool};

impl FrameCopier {
    fn staging(&mut self, desc: &D3D11_TEXTURE2D_DESC) -> Result<ID3D11Texture2D, CaptureError> {
        if let Some((texture, width, height)) = &self.staging
            && (*width, *height) == (desc.Width, desc.Height)
        {
            return Ok(texture.clone());
        }
        let staging_desc = D3D11_TEXTURE2D_DESC {
            Width: desc.Width,
            Height: desc.Height,
            MipLevels: 1,
            ArraySize: 1,
            Format: desc.Format,
            SampleDesc: desc.SampleDesc,
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe {
            self.device
                .CreateTexture2D(&staging_desc, None, Some(&mut texture))
        }
        .map_err(|err| backend("CreateTexture2D", err))?;
        let texture = texture
            .ok_or_else(|| CaptureError::Backend("CreateTexture2D returned no texture".into()))?;
        self.staging = Some((texture.clone(), desc.Width, desc.Height));
        Ok(texture)
    }

    pub(super) fn read_cpu(
        &mut self,
        frame: Direct3D11CaptureFrame,
        texture: &ID3D11Texture2D,
        desc: &D3D11_TEXTURE2D_DESC,
        width: u32,
        height: u32,
    ) -> Result<FramePixels, CaptureError> {
        let staging = self.staging(desc)?;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.context.CopyResource(&staging, texture);
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
        }
        .map_err(|err| backend("Map", err))?;
        let bytes_per_pixel: u32 = if self.hdr { 8 } else { 4 };
        let row = (width * bytes_per_pixel) as usize;
        let pitch = mapped.RowPitch as usize;
        let mut data = pool::take(row * height as usize);
        let mut copied = false;
        if !mapped.pData.is_null() && pitch >= row {
            let bytes = unsafe {
                std::slice::from_raw_parts(mapped.pData as *const u8, pitch * desc.Height as usize)
            };
            for (dst, line) in data.chunks_exact_mut(row).zip(bytes.chunks(pitch)) {
                dst.copy_from_slice(&line[..row]);
            }
            copied = true;
        }
        unsafe { self.context.Unmap(&staging, 0) };
        drop(frame);
        if !copied {
            pool::give(data);
            return Err(CaptureError::Backend(
                "the mapped texture does not have the expected size".into(),
            ));
        }
        if let Some(watch) = &self.watch {
            let mut watch = watch.lock().unwrap_or_else(PoisonError::into_inner);
            watch.frames += 1;
            if !watch.content && has_content(&data, width, height, row, bytes_per_pixel as usize) {
                watch.content = true;
            }
        }
        let signature = signature(&data, width, height, row, bytes_per_pixel as usize);
        if self.last_signature.replace(signature) == Some(signature) {
            counters::record_repeated();
        }
        Ok(if self.hdr {
            FramePixels::Rgba16F {
                data,
                stride: width * 8,
            }
        } else {
            FramePixels::Bgra {
                data,
                stride: width * 4,
            }
        })
    }
}
