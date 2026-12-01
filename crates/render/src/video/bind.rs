use std::sync::Arc;

use super::pipeline::{texture, write};
use super::{CursorTexture, VideoPipeline};
use crate::color::ColorInfo;
use crate::{CursorImage, PlanarLayout as Layout};

impl VideoPipeline {
    pub(super) fn rebuild_bind_group(&mut self, device: &::wgpu::Device) {
        let view = |texture: &::wgpu::Texture| texture.create_view(&Default::default());
        let plane = |texture: &::wgpu::Texture, format, aspect| {
            texture.create_view(&::wgpu::TextureViewDescriptor {
                label: Some("coroom-imported-plane"),
                format: Some(format),
                aspect,
                ..Default::default()
            })
        };
        let (y, u, v, uv) = if let Some((texture, _)) = &self.imported {
            (
                plane(
                    texture,
                    ::wgpu::TextureFormat::R8Unorm,
                    ::wgpu::TextureAspect::Plane0,
                ),
                view(&self.blank_r8),
                view(&self.blank_r8),
                plane(
                    texture,
                    ::wgpu::TextureFormat::Rg8Unorm,
                    ::wgpu::TextureAspect::Plane1,
                ),
            )
        } else {
            let Some(planes) = &self.planes else {
                self.bind_group = None;
                return;
            };
            match planes.layout {
                Layout::I420 | Layout::I444 => (
                    view(&planes.y),
                    view(&planes.u),
                    view(planes.v.as_ref().unwrap_or(&self.blank_r8)),
                    view(&self.blank_rg8),
                ),
                Layout::Nv12 | Layout::P010 => (
                    view(&planes.y),
                    view(&self.blank_r8),
                    view(&self.blank_r8),
                    view(&planes.u),
                ),
            }
        };
        let cursor = view(
            self.cursor
                .as_ref()
                .map_or(&self.blank_rgba, |cursor| &cursor.texture),
        );
        let entry = |binding, resource| ::wgpu::BindGroupEntry { binding, resource };
        self.bind_group = Some(device.create_bind_group(&::wgpu::BindGroupDescriptor {
            label: Some("coroom-yuv"),
            layout: &self.layout,
            entries: &[
                entry(0, ::wgpu::BindingResource::TextureView(&y)),
                entry(1, ::wgpu::BindingResource::TextureView(&u)),
                entry(2, ::wgpu::BindingResource::TextureView(&v)),
                entry(3, ::wgpu::BindingResource::Sampler(&self.sampler)),
                entry(4, self.params.as_entire_binding()),
                entry(5, ::wgpu::BindingResource::TextureView(&uv)),
                entry(6, ::wgpu::BindingResource::TextureView(&cursor)),
            ],
        }));
    }

    pub(crate) fn show_imported(
        &mut self,
        device: &::wgpu::Device,
        texture: ::wgpu::Texture,
        size: (u32, u32),
        image_size: (u32, u32),
    ) {
        let crop = [
            size.0 as f32 / image_size.0.max(1) as f32,
            size.1 as f32 / image_size.1.max(1) as f32,
        ];
        self.imported = Some((texture, crop));
        self.frame_size = size;
        self.color = ColorInfo::SDR;
        self.rebuild_bind_group(device);
    }

    pub(crate) fn set_cursor_image(
        &mut self,
        device: &::wgpu::Device,
        queue: &::wgpu::Queue,
        image: Option<&Arc<CursorImage>>,
    ) {
        let same = match (&self.cursor, image) {
            (Some(current), Some(image)) => {
                Arc::ptr_eq(&current.image, image) || current.image.id == image.id
            }
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.cursor = image.filter(|image| image.is_valid()).map(|image| {
            let size = (image.width, image.height);
            let texture = texture(
                device,
                "coroom-cursor",
                ::wgpu::TextureFormat::Rgba8Unorm,
                size,
            );
            write(queue, &texture, &image.rgba, image.width * 4, size);
            CursorTexture {
                image: Arc::clone(image),
                texture,
            }
        });
        self.rebuild_bind_group(device);
    }
}
