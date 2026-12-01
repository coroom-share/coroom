use std::sync::Arc;

use crate::{BufferPool, ColorSpace, GpuImage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PixelFormat {
    Bgra,
    I420,
    Nv12,
    I444,
    Nv24,
    P010,
    Rgba16F,
    Gpu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawFrame {
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub stride: u32,
    pub data: Vec<u8>,
    pub gpu: Option<GpuImage>,
    pub color: ColorSpace,
    pub pool: Option<Arc<BufferPool>>,
}

impl RawFrame {
    pub fn cpu(
        frame_id: u64,
        (width, height): (u32, u32),
        format: PixelFormat,
        stride: u32,
        data: Vec<u8>,
    ) -> Self {
        Self {
            frame_id,
            width,
            height,
            format,
            stride,
            data,
            gpu: None,
            color: ColorSpace::SDR,
            pool: None,
        }
    }

    pub fn gpu(frame_id: u64, (width, height): (u32, u32), image: GpuImage) -> Self {
        Self {
            gpu: Some(image),
            ..Self::cpu(frame_id, (width, height), PixelFormat::Gpu, 0, Vec::new())
        }
    }

    pub fn with_color(mut self, color: ColorSpace) -> Self {
        self.color = color;
        self
    }

    pub fn with_pool(mut self, pool: Arc<BufferPool>) -> Self {
        self.pool = Some(pool);
        self
    }

    pub fn recycle(self) {
        if let Some(pool) = self.pool {
            pool.give(self.data);
        }
    }

    pub const fn chroma_size(width: u32, height: u32) -> (u32, u32) {
        (width.div_ceil(2), height.div_ceil(2))
    }

    pub const fn i420_len(width: u32, height: u32) -> usize {
        let (cw, ch) = Self::chroma_size(width, height);
        width as usize * height as usize + 2 * (cw as usize * ch as usize)
    }

    pub const fn nv12_len(width: u32, height: u32) -> usize {
        Self::i420_len(width, height)
    }

    pub const fn i444_len(width: u32, height: u32) -> usize {
        3 * width as usize * height as usize
    }

    pub const fn p010_len(width: u32, height: u32) -> usize {
        2 * Self::i420_len(width, height)
    }

    fn y_len(&self, format: PixelFormat, min_stride: u32) -> Option<usize> {
        (self.format == format && self.stride >= min_stride)
            .then(|| self.stride as usize * self.height as usize)
    }

    fn chroma_area(&self) -> usize {
        let (cw, ch) = Self::chroma_size(self.width, self.height);
        cw as usize * ch as usize
    }

    fn three_planes(&self, y_len: usize, c_len: usize) -> Option<(&[u8], &[u8], &[u8])> {
        let y = self.data.get(..y_len)?;
        let u = self.data.get(y_len..y_len + c_len)?;
        let v = self.data.get(y_len + c_len..y_len + 2 * c_len)?;
        Some((y, u, v))
    }

    fn two_planes(&self, y_len: usize, uv_len: usize) -> Option<(&[u8], &[u8])> {
        let y = self.data.get(..y_len)?;
        let uv = self.data.get(y_len..y_len + uv_len)?;
        Some((y, uv))
    }

    pub fn i420_planes(&self) -> Option<(&[u8], &[u8], &[u8])> {
        let y_len = self.y_len(PixelFormat::I420, self.width)?;
        self.three_planes(y_len, self.chroma_area())
    }

    pub fn nv12_planes(&self) -> Option<(&[u8], &[u8])> {
        let y_len = self.y_len(PixelFormat::Nv12, self.width)?;
        self.two_planes(y_len, 2 * self.chroma_area())
    }

    pub fn i444_planes(&self) -> Option<(&[u8], &[u8], &[u8])> {
        let y_len = self.y_len(PixelFormat::I444, self.width)?;
        self.three_planes(y_len, self.width as usize * self.height as usize)
    }

    pub fn nv24_planes(&self) -> Option<(&[u8], &[u8])> {
        let y_len = self.y_len(PixelFormat::Nv24, self.width)?;
        self.two_planes(y_len, 2 * self.width as usize * self.height as usize)
    }

    pub fn p010_planes(&self) -> Option<(&[u8], &[u8])> {
        let y_len = self.y_len(PixelFormat::P010, 2 * self.width)?;
        self.two_planes(y_len, 4 * self.chroma_area())
    }

    pub fn luma(&self) -> Option<&[u8]> {
        match self.format {
            PixelFormat::I420 => self.i420_planes().map(|(y, _, _)| y),
            PixelFormat::Nv12 => self.nv12_planes().map(|(y, _)| y),
            PixelFormat::I444 => self.i444_planes().map(|(y, _, _)| y),
            PixelFormat::Nv24 => self.nv24_planes().map(|(y, _)| y),
            PixelFormat::Bgra | PixelFormat::P010 | PixelFormat::Rgba16F | PixelFormat::Gpu => None,
        }
    }
}
