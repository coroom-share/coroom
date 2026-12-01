use coroom_render::color::{f16_to_f32, srgb_to_linear};
use coroom_render::hdr::{HDR_FORMAT, HdrOutput, headroom, sdr_white_scale};
use coroom_render::wgpu::{create_instance, request_device, select_adapter};

fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = ((bits & 0x7f_ffff) + 0x1000) >> 13;
    if value == 0.0 {
        return sign;
    }
    sign | (((exponent as u32) << 10) + mantissa) as u16
}

fn extent(width: u32) -> ::wgpu::Extent3d {
    ::wgpu::Extent3d {
        width,
        height: 1,
        depth_or_array_layers: 1,
    }
}

fn whole(texture: &::wgpu::Texture) -> ::wgpu::TexelCopyTextureInfo<'_> {
    ::wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: ::wgpu::Origin3d::ZERO,
        aspect: ::wgpu::TextureAspect::All,
    }
}

#[test]
fn white_scale_comes_from_the_display() {
    let mut info = ::wgpu::DisplayHdrInfo::default();
    assert_eq!(sdr_white_scale(&info), 1.0);
    assert_eq!(headroom(&info), 1.0);
    info.luminance = Some(::wgpu::DisplayLuminance {
        max_nits: Some(1000.0),
        sdr_white_nits: Some(240.0),
        ..Default::default()
    });
    assert!((sdr_white_scale(&info) - 3.0).abs() < 1e-6);
    assert!((headroom(&info) - 1000.0 / 240.0).abs() < 1e-4);
}

#[test]
fn composite_linearises_extended_srgb() {
    let instance = create_instance(None);
    let Ok(adapter) = pollster::block_on(select_adapter(&instance, None)) else {
        eprintln!("WARNING: render test skipped, no graphics adapter");
        return;
    };
    let Ok((device, queue)) = pollster::block_on(request_device(&adapter)) else {
        return;
    };
    let mut output = HdrOutput::new(&device, HDR_FORMAT);
    output.set_scale(&queue, 2.5);
    let _ = output.target(&device, (2, 1));
    let values = [[0.5f32, 1.0, 1.8, 1.0], [0.0, 0.2, -0.1, 1.0]];
    let data: Vec<u8> = values
        .iter()
        .flatten()
        .flat_map(|v| f32_to_f16(*v).to_le_bytes())
        .collect();
    let Some(source) = output.texture() else {
        panic!("no intermediate texture");
    };
    queue.write_texture(
        whole(source),
        &data,
        ::wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(16),
            rows_per_image: Some(1),
        },
        extent(2),
    );
    let surface = device.create_texture(&::wgpu::TextureDescriptor {
        label: Some("coroom-hdr-test"),
        size: extent(2),
        mip_level_count: 1,
        sample_count: 1,
        dimension: ::wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        usage: ::wgpu::TextureUsages::RENDER_ATTACHMENT | ::wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = surface.create_view(&Default::default());
    let readback = device.create_buffer(&::wgpu::BufferDescriptor {
        label: Some("coroom-hdr-test"),
        size: 256,
        usage: ::wgpu::BufferUsages::COPY_DST | ::wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    output.composite(&mut encoder, &view);
    encoder.copy_texture_to_buffer(
        whole(&surface),
        ::wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: ::wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(1),
            },
        },
        extent(2),
    );
    queue.submit([encoder.finish()]);
    let slice = readback.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(::wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device
        .poll(::wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })
        .unwrap();
    rx.recv().unwrap().unwrap();
    let mapped = slice.get_mapped_range().unwrap();
    for (pixel, value) in values.iter().enumerate() {
        for (c, channel) in value.iter().take(3).enumerate() {
            let at = pixel * 8 + c * 2;
            let got = f16_to_f32(u16::from_le_bytes([mapped[at], mapped[at + 1]]));
            let want = srgb_to_linear(*channel) * 2.5;
            assert!(
                (got - want).abs() < 0.01 * want.abs().max(1.0),
                "pixel {pixel}, channel {c}: {got} versus {want}"
            );
        }
    }
}
