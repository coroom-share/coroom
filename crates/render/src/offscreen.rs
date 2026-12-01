use std::sync::Arc;

use crate::video::VideoPipeline;
use crate::wgpu::{AdapterSummary, create_instance, request_device, select_adapter};
use crate::{
    CursorImage, CursorOverlay, OutputMode, PresentFrame, PresentMode, Presenter, RenderError,
};

mod readback;

const FORMAT: ::wgpu::TextureFormat = ::wgpu::TextureFormat::Rgba8Unorm;

pub struct OffscreenPresenter {
    device: ::wgpu::Device,
    queue: ::wgpu::Queue,
    format: ::wgpu::TextureFormat,
    target: ::wgpu::Texture,
    width: u32,
    height: u32,
    video: VideoPipeline,
    cursor: Option<CursorOverlay>,
    cursor_image: Option<Arc<CursorImage>>,
    adapter: AdapterSummary,
}

impl OffscreenPresenter {
    pub fn new(width: u32, height: u32) -> Result<Self, RenderError> {
        Self::with_format(width, height, FORMAT)
    }

    pub fn hdr(width: u32, height: u32, headroom: f32) -> Result<Self, RenderError> {
        let mut presenter = Self::with_format(width, height, crate::hdr::HDR_FORMAT)?;
        presenter.video.set_output(OutputMode::Hdr { headroom });
        Ok(presenter)
    }

    fn with_format(
        width: u32,
        height: u32,
        format: ::wgpu::TextureFormat,
    ) -> Result<Self, RenderError> {
        let instance = create_instance(None);
        let adapter = pollster::block_on(select_adapter(&instance, None))?;
        let (device, queue) = pollster::block_on(request_device(&adapter))?;
        let width = width.max(1);
        let height = height.max(1);
        let target = Self::create_target(&device, format, width, height);
        let video = VideoPipeline::new(&device, &queue, format);
        Ok(Self {
            device,
            queue,
            format,
            target,
            width,
            height,
            video,
            cursor: None,
            cursor_image: None,
            adapter: AdapterSummary::from_info(&adapter.get_info()),
        })
    }

    fn create_target(
        device: &::wgpu::Device,
        format: ::wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> ::wgpu::Texture {
        device.create_texture(&::wgpu::TextureDescriptor {
            label: Some("coroom-offscreen"),
            size: ::wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: ::wgpu::TextureDimension::D2,
            format,
            usage: ::wgpu::TextureUsages::RENDER_ATTACHMENT | ::wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    pub fn adapter(&self) -> &AdapterSummary {
        &self.adapter
    }

    pub fn has_16bit_textures(&self) -> bool {
        self.device
            .features()
            .contains(::wgpu::Features::TEXTURE_FORMAT_16BIT_NORM)
    }
}

impl Presenter for OffscreenPresenter {
    fn present_mode(&self) -> PresentMode {
        PresentMode::Immediate
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::Unsupported("zero size".into()));
        }
        self.width = width;
        self.height = height;
        self.target = Self::create_target(&self.device, self.format, width, height);
        Ok(())
    }

    fn set_cursor(&mut self, cursor: CursorOverlay) {
        self.cursor = Some(cursor);
    }

    fn set_cursor_image(&mut self, image: Option<Arc<CursorImage>>) {
        self.cursor_image = image;
    }

    fn present(&mut self, frame: &PresentFrame) -> Result<(), RenderError> {
        self.video.upload(&self.device, &self.queue, frame)?;
        self.video
            .set_cursor_image(&self.device, &self.queue, self.cursor_image.as_ref());
        self.video.update_params(
            &self.queue,
            [0.0, 0.0, self.width as f32, self.height as f32],
            self.cursor,
        );
        let view = self.target.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&::wgpu::CommandEncoderDescriptor {
                label: Some("coroom-offscreen"),
            });
        {
            let mut pass = encoder
                .begin_render_pass(&::wgpu::RenderPassDescriptor {
                    label: Some("coroom-offscreen"),
                    color_attachments: &[Some(::wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: ::wgpu::Operations {
                            load: ::wgpu::LoadOp::Clear(::wgpu::Color::BLACK),
                            store: ::wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            self.video.draw(&mut pass);
        }
        self.queue.submit([encoder.finish()]);
        Ok(())
    }
}
