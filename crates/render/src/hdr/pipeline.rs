const SHADER: &str = r"
struct Params { scale: vec4<f32> };
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: Params;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index & 2u) * 2 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn srgb_to_linear(v: vec3<f32>) -> vec3<f32> {
    let a = abs(v);
    let low = a / 12.92;
    let high = pow((a + 0.055) / 1.055, vec3<f32>(2.4));
    return sign(v) * select(high, low, a <= vec3<f32>(0.04045));
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = textureLoad(source, vec2<i32>(position.xy), 0);
    return vec4<f32>(srgb_to_linear(texel.rgb) * params.scale.x, 1.0);
}
";

pub(super) fn composite_pipeline(
    device: &::wgpu::Device,
    surface_format: ::wgpu::TextureFormat,
) -> (::wgpu::RenderPipeline, ::wgpu::BindGroupLayout) {
    let shader = device.create_shader_module(::wgpu::ShaderModuleDescriptor {
        label: Some("coroom-hdr"),
        source: ::wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&::wgpu::BindGroupLayoutDescriptor {
        label: Some("coroom-hdr"),
        entries: &[
            ::wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: ::wgpu::ShaderStages::FRAGMENT,
                ty: ::wgpu::BindingType::Texture {
                    sample_type: ::wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: ::wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            ::wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: ::wgpu::ShaderStages::FRAGMENT,
                ty: ::wgpu::BindingType::Buffer {
                    ty: ::wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&::wgpu::PipelineLayoutDescriptor {
        label: Some("coroom-hdr"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&::wgpu::RenderPipelineDescriptor {
        label: Some("coroom-hdr"),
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
                format: surface_format,
                blend: None,
                write_mask: ::wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    (pipeline, layout)
}
