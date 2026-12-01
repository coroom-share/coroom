mod bind;
mod params;
mod pipeline;
mod planes;
#[cfg(test)]
mod tests;
mod upload;

use std::sync::Arc;

use crate::CursorImage;
use crate::color::{ColorInfo, OutputMode};

pub use params::video_rect;

pub const CURSOR_SIDE: f32 = 8.0;

struct CursorTexture {
    image: Arc<CursorImage>,
    texture: ::wgpu::Texture,
}

pub(crate) struct VideoPipeline {
    pipeline: ::wgpu::RenderPipeline,
    layout: ::wgpu::BindGroupLayout,
    sampler: ::wgpu::Sampler,
    params: ::wgpu::Buffer,
    blank_r8: ::wgpu::Texture,
    blank_rg8: ::wgpu::Texture,
    blank_rgba: ::wgpu::Texture,
    planes: Option<planes::Planes>,
    imported: Option<(::wgpu::Texture, [f32; 2])>,
    cursor: Option<CursorTexture>,
    bind_group: Option<::wgpu::BindGroup>,
    frame_size: (u32, u32),
    color: ColorInfo,
    output: OutputMode,
    sixteen_bit: bool,
    warned_p010: bool,
}

impl VideoPipeline {
    pub(crate) fn set_output(&mut self, output: OutputMode) {
        self.output = output;
    }

    pub(crate) fn frame_size(&self) -> (u32, u32) {
        self.frame_size
    }

    pub(crate) fn draw(&self, pass: &mut ::wgpu::RenderPass<'_>) {
        if let Some(bind_group) = &self.bind_group {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
