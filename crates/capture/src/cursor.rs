use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorState {
    pub x: i32,
    pub y: i32,
    pub visible: bool,
    pub shape_id: u64,
}

pub const CURSOR_MAX_SIDE: u32 = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorShape {
    pub shape_id: u64,
    pub width: u32,
    pub height: u32,
    pub hotspot_x: u32,
    pub hotspot_y: u32,
    pub rgba: Vec<u8>,
}

impl CursorShape {
    pub fn is_visible(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0)
    }

    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= CURSOR_MAX_SIDE
            && self.height <= CURSOR_MAX_SIDE
            && self.hotspot_x < self.width
            && self.hotspot_y < self.height
            && self.rgba.len() == self.width as usize * self.height as usize * 4
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CursorUpdate {
    pub cursor: CursorState,
    pub shape: Option<Arc<CursorShape>>,
}
