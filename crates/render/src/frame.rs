use crate::{ColorInfo, PlanarImage, VulkanFrame};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorOverlay {
    pub x: i32,
    pub y: i32,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorImage {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub hotspot_x: u32,
    pub hotspot_y: u32,
    pub rgba: Vec<u8>,
}

impl CursorImage {
    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= 512
            && self.height <= 512
            && self.rgba.len() == self.width as usize * self.height as usize * 4
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentImage {
    Planar(PlanarImage),
    I420 {
        y: Vec<u8>,
        u: Vec<u8>,
        v: Vec<u8>,
        y_stride: u32,
        uv_stride: u32,
    },
    Nv12 {
        y: Vec<u8>,
        uv: Vec<u8>,
        y_stride: u32,
        uv_stride: u32,
    },
    I444 {
        y: Vec<u8>,
        u: Vec<u8>,
        v: Vec<u8>,
        y_stride: u32,
        uv_stride: u32,
    },
    P010 {
        y: Vec<u8>,
        uv: Vec<u8>,
        y_stride: u32,
        uv_stride: u32,
    },
    Vulkan(VulkanFrame),
    Gpu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentFrame {
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
    pub image: PresentImage,
    pub color: ColorInfo,
}
