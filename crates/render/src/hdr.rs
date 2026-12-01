use bytemuck::{Pod, Zeroable};

mod pipeline;

pub const HDR_FORMAT: ::wgpu::TextureFormat = ::wgpu::TextureFormat::Rgba16Float;

pub fn sdr_white_scale(info: &::wgpu::DisplayHdrInfo) -> f32 {
    info.luminance
        .and_then(|luminance| luminance.sdr_white_nits)
        .filter(|nits| nits.is_finite() && *nits > 0.0)
        .map_or(1.0, |nits| nits / 80.0)
}

pub fn headroom(info: &::wgpu::DisplayHdrInfo) -> f32 {
    info.tone_map_headroom()
        .filter(|h| h.is_finite())
        .map_or(1.0, |h| h.max(1.0))
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Params {
    scale: [f32; 4],
}

type Target = (::wgpu::Texture, ::wgpu::TextureView, ::wgpu::BindGroup);

pub struct HdrOutput {
    pipeline: ::wgpu::RenderPipeline,
    layout: ::wgpu::BindGroupLayout,
    params: ::wgpu::Buffer,
    target: Option<Target>,
    size: (u32, u32),
}

impl std::fmt::Debug for HdrOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HdrOutput")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl HdrOutput {
    pub fn new(device: &::wgpu::Device, surface_format: ::wgpu::TextureFormat) -> Self {
        let (pipeline, layout) = pipeline::composite_pipeline(device, surface_format);
        let params = device.create_buffer(&::wgpu::BufferDescriptor {
            label: Some("coroom-hdr-params"),
            size: std::mem::size_of::<Params>() as u64,
            usage: ::wgpu::BufferUsages::UNIFORM | ::wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            layout,
            params,
            target: None,
            size: (0, 0),
        }
    }

    pub fn set_scale(&self, queue: &::wgpu::Queue, scale: f32) {
        let params = Params {
            scale: [scale.max(0.0), 0.0, 0.0, 0.0],
        };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
    }

    pub fn target(&mut self, device: &::wgpu::Device, size: (u32, u32)) -> &::wgpu::TextureView {
        let size = (size.0.max(1), size.1.max(1));
        if self.size != size {
            self.target = None;
            self.size = size;
        }
        let (layout, params) = (&self.layout, &self.params);
        let (_, view, _) = self
            .target
            .get_or_insert_with(|| create_target(device, layout, params, size));
        view
    }

    pub fn texture(&self) -> Option<&::wgpu::Texture> {
        self.target.as_ref().map(|(texture, _, _)| texture)
    }

    pub fn composite(&self, encoder: &mut ::wgpu::CommandEncoder, surface: &::wgpu::TextureView) {
        let Some((_, _, bind_group)) = &self.target else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&::wgpu::RenderPassDescriptor {
            label: Some("coroom-hdr"),
            color_attachments: &[Some(::wgpu::RenderPassColorAttachment {
                view: surface,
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
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn create_target(
    device: &::wgpu::Device,
    layout: &::wgpu::BindGroupLayout,
    params: &::wgpu::Buffer,
    (width, height): (u32, u32),
) -> Target {
    let texture = device.create_texture(&::wgpu::TextureDescriptor {
        label: Some("coroom-hdr-intermediate"),
        size: ::wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: ::wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        usage: ::wgpu::TextureUsages::RENDER_ATTACHMENT
            | ::wgpu::TextureUsages::TEXTURE_BINDING
            | ::wgpu::TextureUsages::COPY_SRC
            | ::wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let bind_group = device.create_bind_group(&::wgpu::BindGroupDescriptor {
        label: Some("coroom-hdr"),
        layout,
        entries: &[
            ::wgpu::BindGroupEntry {
                binding: 0,
                resource: ::wgpu::BindingResource::TextureView(&view),
            },
            ::wgpu::BindGroupEntry {
                binding: 1,
                resource: params.as_entire_binding(),
            },
        ],
    });
    (texture, view, bind_group)
}
