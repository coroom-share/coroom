use super::{FORMAT, OffscreenPresenter};
use crate::RenderError;

impl OffscreenPresenter {
    pub fn read_pixels_f32(&self) -> Result<Vec<[f32; 4]>, RenderError> {
        if self.format != crate::hdr::HDR_FORMAT {
            return Err(RenderError::Unsupported(
                "the target is not Rgba16Float".into(),
            ));
        }
        let bytes = self.read_bytes(8)?;
        Ok(bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|px| {
                let half =
                    |i: usize| crate::color::f16_to_f32(u16::from_le_bytes([px[i], px[i + 1]]));
                [half(0), half(2), half(4), half(6)]
            })
            .collect())
    }

    pub fn read_pixels(&self) -> Result<Vec<u8>, RenderError> {
        if self.format != FORMAT {
            return Err(RenderError::Unsupported(
                "the target is not Rgba8Unorm".into(),
            ));
        }
        self.read_bytes(4)
    }

    fn read_bytes(&self, bytes_per_pixel: u32) -> Result<Vec<u8>, RenderError> {
        let row = self.width * bytes_per_pixel;
        let padded = row.div_ceil(::wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * ::wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&::wgpu::BufferDescriptor {
            label: Some("coroom-offscreen-readback"),
            size: u64::from(padded) * u64::from(self.height),
            usage: ::wgpu::BufferUsages::COPY_DST | ::wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&::wgpu::CommandEncoderDescriptor {
                label: Some("coroom-offscreen-readback"),
            });
        encoder.copy_texture_to_buffer(
            ::wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: ::wgpu::Origin3d::ZERO,
                aspect: ::wgpu::TextureAspect::All,
            },
            ::wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: ::wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(self.height),
                },
            },
            ::wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(::wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        self.device
            .poll(::wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .map_err(|err| RenderError::Backend(format!("waiting for the GPU: {err}")))?;
        rx.recv()
            .map_err(|_| RenderError::Backend("the texture readback did not finish".into()))?
            .map_err(|err| RenderError::Backend(format!("texture readback: {err}")))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|err| RenderError::Backend(format!("texture readback: {err:?}")))?;
        let mut pixels = Vec::with_capacity((row * self.height) as usize);
        for line in mapped.chunks(padded as usize).take(self.height as usize) {
            pixels.extend_from_slice(&line[..row as usize]);
        }
        drop(mapped);
        buffer.unmap();
        Ok(pixels)
    }
}
