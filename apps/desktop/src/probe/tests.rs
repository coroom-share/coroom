use super::*;
use coroom_session::loopback::DecodedFrame;

fn planar(present: PresentFrame, layout: PlanarLayout) -> PlanarImage {
    let PresentImage::Planar(image) = present.image else {
        panic!("expected a planar image");
    };
    assert_eq!(image.layout, layout);
    image
}

#[test]
fn i420_frames_travel_in_one_buffer_with_plane_offsets() {
    let frame = RawFrame::cpu(4, (4, 2), PixelFormat::I420, 4, (0..12).collect());
    let image = planar(to_present_frame(frame).unwrap(), PlanarLayout::I420);
    assert_eq!(&image.plane(0)[..8], &(0..8).collect::<Vec<u8>>()[..]);
    assert_eq!(&image.plane(1)[..2], &[8, 9]);
    assert_eq!(&image.plane(2)[..2], &[10, 11]);
    assert_eq!(
        image.planes.map(|p| (p.offset, p.stride)),
        [(0, 4), (8, 2), (10, 2)]
    );
    assert_eq!(image.data.len(), 12, "no copies or cuts");
}

#[test]
fn nv12_frames_pass_through() {
    let frame = RawFrame::cpu(4, (4, 2), PixelFormat::Nv12, 4, (0..12).collect());
    let image = planar(to_present_frame(frame).unwrap(), PlanarLayout::Nv12);
    assert_eq!(&image.plane(0)[..8], &(0..8).collect::<Vec<u8>>()[..]);
    assert_eq!(image.plane(1), &[8, 9, 10, 11]);
    assert_eq!(
        image.planes[..2]
            .iter()
            .map(|p| (p.offset, p.stride))
            .collect::<Vec<_>>(),
        [(0, 4), (8, 4)]
    );
}

#[test]
fn ten_bit_and_full_chroma_frames_pass_through_with_their_colour() {
    let p010 = RawFrame::cpu(5, (2, 2), PixelFormat::P010, 4, (0..12).collect())
        .with_color(ColorSpace::HDR10);
    let present = to_present_frame(p010).unwrap();
    assert_eq!(present.color, ColorInfo::HDR10);
    let image = planar(present, PlanarLayout::P010);
    assert_eq!(image.plane(0).len(), 12);
    assert_eq!(image.plane(1), &[8, 9, 10, 11]);
    assert_eq!((image.planes[0].stride, image.planes[1].stride), (4, 4));
    let i444 = RawFrame::cpu(6, (2, 1), PixelFormat::I444, 2, (0..6).collect());
    let present = to_present_frame(i444).unwrap();
    assert_eq!(present.color, ColorInfo::SDR);
    let image = planar(present, PlanarLayout::I444);
    assert_eq!(
        (&image.plane(1)[..2], image.plane(2)),
        (&[2, 3][..], &[4, 5][..])
    );
}

#[test]
fn pooled_buffers_return_to_the_decoder_pool() {
    let pool = BufferPool::shared();
    let frame =
        RawFrame::cpu(4, (4, 2), PixelFormat::Nv12, 4, pool.take(12)).with_pool(Arc::clone(&pool));
    assert_eq!(pool.free_count(), 0);
    let present = to_present_frame(frame).unwrap();
    drop(present);
    assert_eq!(pool.free_count(), 1, "returned when the image is released");
    let short = RawFrame::cpu(4, (4, 2), PixelFormat::Nv12, 4, vec![0; 11]);
    assert!(to_present_frame(short).is_err());
}

#[test]
fn cursor_shapes_reach_the_presenter() {
    let shape = Arc::new(coroom_session::capture::synthetic::cursor_shape());
    let mut sink = PresenterSink::new(NullPresenter::new());
    let frame = RawFrame::cpu(
        1,
        (2, 2),
        PixelFormat::I420,
        2,
        vec![16, 16, 16, 16, 128, 128],
    );
    let cursor = coroom_session::capture::CursorState {
        x: 1,
        y: 1,
        visible: true,
        shape_id: shape.shape_id,
    };
    for _ in 0..2 {
        sink.present(DecodedFrame {
            frame: frame.clone(),
            cursor: Some(cursor),
            cursor_shape: Some(Arc::clone(&shape)),
        })
        .unwrap();
    }
    let image = sink.presenter().cursor_image().expect("shape").clone();
    assert_eq!((image.id, image.width), (shape.shape_id, shape.width));
    assert_eq!(image.rgba, shape.rgba);
}

#[test]
fn non_i420_frames_are_rejected() {
    let frame = RawFrame::cpu(4, (4, 2), PixelFormat::Bgra, 16, vec![0; 32]);
    assert!(to_present_frame(frame).is_err());
}

#[test]
fn gpu_frames_reach_the_presenter_without_copies() {
    use coroom_session::codec::gpu::OpaqueImage;

    let opaque = GpuImage::Opaque(Arc::new(OpaqueImage {
        kind: "vaapi".into(),
        keepalive: Arc::new(()),
    }));
    let frame = RawFrame::gpu(7, (64, 32), opaque);
    let present = to_present_frame(frame.clone()).unwrap();
    assert_eq!(present.image, PresentImage::Gpu);
    assert_eq!((present.width, present.height), (64, 32));
    let mut sink = PresenterSink::new(NullPresenter::new());
    sink.present(DecodedFrame {
        frame,
        cursor: None,
        cursor_shape: None,
    })
    .unwrap();
    assert_eq!(sink.cpu_copies(), 0);
    let empty = RawFrame {
        gpu: None,
        ..RawFrame::gpu(
            8,
            (2, 2),
            GpuImage::Opaque(Arc::new(OpaqueImage {
                kind: "x".into(),
                keepalive: Arc::new(()),
            })),
        )
    };
    assert!(to_present_frame(empty).is_err());
    assert!(matches!(decode_output_for(None), DecodeOutput::Cpu));
}

#[test]
fn options_describe_themselves() {
    let mut options = ProbeOptions::h264(
        Source::Synthetic,
        LoopbackConfig {
            frames: Some(600),
            ..LoopbackConfig::default()
        },
    );
    assert_eq!(
        options.to_string(),
        "synthetic source, 1920×1080 at 60 fps, 10000 kbit/s, H.264 4:2:0 SDR (encoder auto, decoder auto), 600 frames"
    );
    options.codec = Codec::Av1;
    options.encoder = Some(Backend::Software);
    assert!(
        options
            .to_string()
            .contains("AV1 4:2:0 SDR (encoder software")
    );
    options.config.hdr = true;
    assert!(options.to_string().contains("AV1 4:2:0 HDR10 10 bits"));
}
