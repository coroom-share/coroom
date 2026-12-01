use super::VideoPipeline;
use super::params::Params;
use crate::color::{ColorInfo, OutputMode};

pub(super) fn texture(
    device: &::wgpu::Device,
    label: &str,
    format: ::wgpu::TextureFormat,
    (width, height): (u32, u32),
) -> ::wgpu::Texture {
    device.create_texture(&::wgpu::TextureDescriptor {
        label: Some(label),
        size: ::wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: ::wgpu::TextureDimension::D2,
        format,
        usage: ::wgpu::TextureUsages::TEXTURE_BINDING | ::wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub(super) fn write(
    queue: &::wgpu::Queue,
    texture: &::wgpu::Texture,
    data: &[u8],
    bytes_per_row: u32,
    (width, height): (u32, u32),
) {
    queue.write_texture(
        ::wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: ::wgpu::Origin3d::ZERO,
            aspect: ::wgpu::TextureAspect::All,
        },
        data,
        ::wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes_per_row),
            rows_per_image: Some(height),
        },
        ::wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

fn bind_group_layout(device: &::wgpu::Device) -> ::wgpu::BindGroupLayout {
    let entry = |binding, ty| ::wgpu::BindGroupLayoutEntry {
        binding,
        visibility: ::wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let texture = ::wgpu::BindingType::Texture {
        sample_type: ::wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: ::wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    device.create_bind_group_layout(&::wgpu::BindGroupLayoutDescriptor {
        label: Some("coroom-yuv"),
        entries: &[
            entry(0, texture),
            entry(1, texture),
            entry(2, texture),
            entry(
                3,
                ::wgpu::BindingType::Sampler(::wgpu::SamplerBindingType::Filtering),
            ),
            entry(
                4,
                ::wgpu::BindingType::Buffer {
                    ty: ::wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            entry(5, texture),
            entry(6, texture),
        ],
    })
}

fn render_pipeline(
    device: &::wgpu::Device,
    layout: &::wgpu::BindGroupLayout,
    target_format: ::wgpu::TextureFormat,
) -> ::wgpu::RenderPipeline {
    let shader = device.create_shader_module(::wgpu::ShaderModuleDescriptor {
        label: Some("coroom-yuv"),
        source: ::wgpu::ShaderSource::Wgsl(include_str!("../yuv.wgsl").into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&::wgpu::PipelineLayoutDescriptor {
        label: Some("coroom-yuv"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&::wgpu::RenderPipelineDescriptor {
        label: Some("coroom-yuv"),
        layout: Some(&pipeline_layout),
        vertex: ::wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: ::wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: ::wgpu::MultisampleState::default(),
        fragment: Some(::wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(::wgpu::ColorTargetState {
                format: target_format,
                blend: None,
                write_mask: ::wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl VideoPipeline {
    pub(crate) fn new(
        device: &::wgpu::Device,
        queue: &::wgpu::Queue,
        target_format: ::wgpu::TextureFormat,
    ) -> Self {
        let layout = bind_group_layout(device);
        let pipeline = render_pipeline(device, &layout, target_format);
        let sampler = device.create_sampler(&::wgpu::SamplerDescriptor {
            label: Some("coroom-yuv"),
            address_mode_u: ::wgpu::AddressMode::ClampToEdge,
            address_mode_v: ::wgpu::AddressMode::ClampToEdge,
            mag_filter: ::wgpu::FilterMode::Linear,
            min_filter: ::wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let params = device.create_buffer(&::wgpu::BufferDescriptor {
            label: Some("coroom-yuv-params"),
            size: std::mem::size_of::<Params>() as u64,
            usage: ::wgpu::BufferUsages::UNIFORM | ::wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let blank = |label, format, texel: &[u8]| {
            let blank = texture(device, label, format, (1, 1));
            write(queue, &blank, texel, texel.len() as u32, (1, 1));
            blank
        };
        let blank_r8 = blank("coroom-blank-r8", ::wgpu::TextureFormat::R8Unorm, &[128]);
        let blank_rg8 = blank(
            "coroom-blank-rg8",
            ::wgpu::TextureFormat::Rg8Unorm,
            &[128, 128],
        );
        let blank_rgba = blank(
            "coroom-blank-rgba",
            ::wgpu::TextureFormat::Rgba8Unorm,
            &[0, 0, 0, 0],
        );
        let output = if target_format == crate::hdr::HDR_FORMAT {
            OutputMode::Hdr { headroom: 1.0 }
        } else {
            OutputMode::Sdr
        };
        Self {
            pipeline,
            layout,
            sampler,
            params,
            blank_r8,
            blank_rg8,
            blank_rgba,
            planes: None,
            imported: None,
            cursor: None,
            bind_group: None,
            frame_size: (0, 0),
            color: ColorInfo::SDR,
            output,
            sixteen_bit: device
                .features()
                .contains(::wgpu::Features::TEXTURE_FORMAT_16BIT_NORM),
            warned_p010: false,
        }
    }
}
