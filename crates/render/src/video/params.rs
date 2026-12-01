use bytemuck::{Pod, Zeroable};

use super::{CURSOR_SIDE, VideoPipeline};
use crate::color::{OutputMode, yuv_to_rgb};
use crate::{CursorOverlay, PlanarLayout as Layout};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(super) struct Params {
    video_rect: [f32; 4],
    cursor: [f32; 4],
    cursor_rect: [f32; 4],
    mode: [f32; 4],
    yuv_r: [f32; 4],
    yuv_g: [f32; 4],
    yuv_b: [f32; 4],
    color: [f32; 4],
}

pub fn video_rect(frame: (u32, u32), target: (u32, u32)) -> [f32; 4] {
    let (fw, fh) = (frame.0.max(1) as f32, frame.1.max(1) as f32);
    let (tw, th) = (target.0.max(1) as f32, target.1.max(1) as f32);
    let scale = (tw / fw).min(th / fh);
    let (w, h) = (fw * scale, fh * scale);
    [(tw - w) / 2.0, (th - h) / 2.0, w, h]
}

fn depth(layout: Layout) -> (u8, f32) {
    match layout {
        Layout::P010 => (10, 65535.0 / 64.0),
        _ => (8, 255.0),
    }
}

impl VideoPipeline {
    pub(crate) fn update_params(
        &self,
        queue: &::wgpu::Queue,
        area: [f32; 4],
        cursor: Option<CursorOverlay>,
    ) {
        let fitted = video_rect(
            self.frame_size,
            (area[2].max(1.0) as u32, area[3].max(1.0) as u32),
        );
        let rect = [
            area[0] + fitted[0],
            area[1] + fitted[1],
            fitted[2],
            fitted[3],
        ];
        let layout = if self.imported.is_some() {
            Layout::Nv12
        } else {
            self.planes
                .as_ref()
                .map_or(Layout::I420, |planes| planes.layout)
        };
        let crop = self.imported.as_ref().map_or([1.0, 1.0], |(_, crop)| *crop);
        let (bits, scale) = depth(layout);
        let [yuv_r, yuv_g, yuv_b] = yuv_to_rgb(self.color, bits, scale);
        let (hdr, headroom) = match self.output {
            OutputMode::Sdr => (0.0, 1.0),
            OutputMode::Hdr { headroom } => (1.0, headroom.max(1.0)),
        };
        let mut params = Params {
            video_rect: rect,
            cursor: [0.0; 4],
            cursor_rect: [0.0; 4],
            mode: [
                if layout.semiplanar() { 1.0 } else { 0.0 },
                0.0,
                crop[0],
                crop[1],
            ],
            yuv_r,
            yuv_g,
            yuv_b,
            color: [if self.color.pq { 1.0 } else { 0.0 }, hdr, headroom, 0.0],
        };
        if let Some(cursor) = cursor
            && cursor.visible
            && self.frame_size.0 > 0
            && self.frame_size.1 > 0
        {
            let sx = rect[2] / self.frame_size.0 as f32;
            let sy = rect[3] / self.frame_size.1 as f32;
            let (x, y) = (
                rect[0] + cursor.x as f32 * sx,
                rect[1] + cursor.y as f32 * sy,
            );
            match &self.cursor {
                Some(shape) => {
                    let image = &shape.image;
                    params.cursor_rect = [
                        x - image.hotspot_x as f32 * sx,
                        y - image.hotspot_y as f32 * sy,
                        image.width as f32 * sx,
                        image.height as f32 * sy,
                    ];
                    params.mode[1] = 2.0;
                }
                None => {
                    params.cursor = [x, y, CURSOR_SIDE / 2.0, 1.0];
                    params.mode[1] = 1.0;
                }
            }
        }
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
    }
}
