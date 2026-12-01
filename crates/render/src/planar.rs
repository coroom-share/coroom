use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanarLayout {
    I420,
    Nv12,
    I444,
    P010,
}

impl PlanarLayout {
    pub const fn planes(self) -> usize {
        if self.semiplanar() { 2 } else { 3 }
    }

    pub const fn semiplanar(self) -> bool {
        matches!(self, PlanarLayout::Nv12 | PlanarLayout::P010)
    }

    pub const fn plane_extents(self, width: u32, height: u32) -> [(u32, u32); 3] {
        let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
        match self {
            PlanarLayout::I420 => [(width, height), (cw, ch), (cw, ch)],
            PlanarLayout::Nv12 => [(width, height), (2 * cw, ch), (0, 0)],
            PlanarLayout::I444 => [(width, height), (width, height), (width, height)],
            PlanarLayout::P010 => [(2 * width, height), (4 * cw, ch), (0, 0)],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlaneRegion {
    pub offset: usize,
    pub stride: u32,
}

pub trait Recycle: Send + Sync {
    fn recycle(&self, buffer: Vec<u8>);
}

pub struct PlaneBuffer {
    data: Vec<u8>,
    recycle: Option<Arc<dyn Recycle>>,
}

impl PlaneBuffer {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            recycle: None,
        }
    }

    pub fn recycled(data: Vec<u8>, recycle: Arc<dyn Recycle>) -> Self {
        Self {
            data,
            recycle: Some(recycle),
        }
    }
}

impl Deref for PlaneBuffer {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.data
    }
}

impl Drop for PlaneBuffer {
    fn drop(&mut self) {
        if let Some(recycle) = self.recycle.take() {
            recycle.recycle(std::mem::take(&mut self.data));
        }
    }
}

impl fmt::Debug for PlaneBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaneBuffer")
            .field("len", &self.data.len())
            .field("recycled", &self.recycle.is_some())
            .finish()
    }
}

impl Clone for PlaneBuffer {
    fn clone(&self) -> Self {
        Self::new(self.data.clone())
    }
}

impl PartialEq for PlaneBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl Eq for PlaneBuffer {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanarImage {
    pub layout: PlanarLayout,
    pub data: PlaneBuffer,
    pub planes: [PlaneRegion; 3],
}

impl PlanarImage {
    pub fn compact(
        layout: PlanarLayout,
        width: u32,
        height: u32,
        y_stride: u32,
        data: PlaneBuffer,
    ) -> Self {
        let extents = layout.plane_extents(width, height);
        let mut planes = [PlaneRegion::default(); 3];
        let mut offset = y_stride as usize * height as usize;
        planes[0] = PlaneRegion {
            offset: 0,
            stride: y_stride,
        };
        for (plane, (row, rows)) in planes.iter_mut().zip(extents).skip(1) {
            if rows == 0 {
                break;
            }
            *plane = PlaneRegion {
                offset,
                stride: row,
            };
            offset += row as usize * rows as usize;
        }
        Self {
            layout,
            data,
            planes,
        }
    }

    pub fn plane(&self, index: usize) -> &[u8] {
        self.planes
            .get(index)
            .and_then(|region| self.data.get(region.offset..))
            .unwrap_or(&[])
    }
}
