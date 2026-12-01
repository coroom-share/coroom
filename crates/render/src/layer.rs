use std::sync::Arc;

use crate::video::VideoPipeline;
use crate::wgpu::VideoImporter;
use crate::{CursorImage, CursorOverlay, OutputMode, PresentFrame, PresentImage, RenderError};

pub struct VideoLayer {
    video: VideoPipeline,
    cursor: Option<CursorOverlay>,
    cursor_image: Option<Arc<CursorImage>>,
    copies: u32,
    last_frame: Option<u64>,
}

impl std::fmt::Debug for VideoLayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoLayer")
            .field("frame_size", &self.video.frame_size())
            .field("last_frame", &self.last_frame)
            .field("copies", &self.copies)
            .finish_non_exhaustive()
    }
}

impl VideoLayer {
    pub fn new(
        device: &::wgpu::Device,
        queue: &::wgpu::Queue,
        format: ::wgpu::TextureFormat,
    ) -> Self {
        Self {
            video: VideoPipeline::new(device, queue, format),
            cursor: None,
            cursor_image: None,
            copies: 0,
            last_frame: None,
        }
    }

    pub fn upload(
        &mut self,
        device: &::wgpu::Device,
        queue: &::wgpu::Queue,
        importer: Option<&VideoImporter>,
        frame: &PresentFrame,
    ) -> Result<(), RenderError> {
        if self.last_frame == Some(frame.frame_id) {
            return Ok(());
        }
        match &frame.image {
            PresentImage::Vulkan(image) => {
                let Some(importer) = importer else {
                    return Err(RenderError::Unsupported(
                        "the window does not share its Vulkan device with the decoder".into(),
                    ));
                };
                importer.import(device, queue, &mut self.video, image)?;
                self.copies = 0;
            }
            _ => {
                self.video.upload(device, queue, frame)?;
                self.copies = 1;
            }
        }
        self.last_frame = Some(frame.frame_id);
        Ok(())
    }

    pub fn set_output(&mut self, output: OutputMode) {
        self.video.set_output(output);
    }

    pub fn set_cursor(
        &mut self,
        device: &::wgpu::Device,
        queue: &::wgpu::Queue,
        cursor: Option<CursorOverlay>,
        image: Option<Arc<CursorImage>>,
    ) {
        self.cursor = cursor;
        self.cursor_image = image;
        self.video
            .set_cursor_image(device, queue, self.cursor_image.as_ref());
    }

    pub fn place(&self, queue: &::wgpu::Queue, area: [f32; 4]) {
        self.video.update_params(queue, area, self.cursor);
    }

    pub fn draw(&self, pass: &mut ::wgpu::RenderPass<'_>) {
        self.video.draw(pass);
    }

    pub fn frame_size(&self) -> Option<(u32, u32)> {
        let size = self.video.frame_size();
        (size.0 > 0 && size.1 > 0).then_some(size)
    }

    pub fn last_frame(&self) -> Option<u64> {
        self.last_frame
    }

    pub fn cpu_copies(&self) -> u32 {
        self.copies
    }
}
