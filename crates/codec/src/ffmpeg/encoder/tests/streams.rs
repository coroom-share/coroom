use rsmpeg::avcodec::{AVCodec, AVCodecContext};
use rsmpeg::avutil::AVFrame;
use rsmpeg::ffi;

use super::super::FfmpegEncoder;
use super::super::drain::read_packet;
use super::config;
use crate::color::VideoFormat;
use crate::ffmpeg::probe::test_pattern;
use crate::ffmpeg::{FfmpegDecoder, open_codec};
use crate::{Backend, Codec, DecoderBackend, EncodedSlice, Encoder, EncoderConfig};

#[test]
fn svt_av1_encodes_hdr10() {
    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap();
    encoder
        .configure(&EncoderConfig {
            width: 256,
            height: 256,
            format: VideoFormat::HDR10_420,
            ..config(Codec::Av1)
        })
        .unwrap();
    assert!(
        encoder.unused_options().is_empty(),
        "{:?}",
        encoder.unused_options()
    );
    let mut out = 0;
    for id in 0..4 {
        out += encoder.encode(&test_pattern(256, id)).unwrap().len();
    }
    assert!(out > 0, "SVT-AV1 delivered 10-bit packets");
}

#[test]
fn real_h264_slices_are_split_and_decode() {
    let Some(codec) = AVCodec::find_encoder_by_name(c"libopenh264") else {
        eprintln!("WARNING: this FFmpeg build has no libopenh264; skipping");
        return;
    };
    let (w, h) = (320i32, 192i32);
    let mut ctx = AVCodecContext::new(&codec);
    ctx.set_width(w);
    ctx.set_height(h);
    ctx.set_time_base(ffi::AVRational { num: 1, den: 30 });
    ctx.set_pix_fmt(ffi::AV_PIX_FMT_YUV420P);
    ctx.set_bit_rate(1_000_000);
    open_codec(&mut ctx, &[("slices", "4".to_owned())]).unwrap();
    let mut decoder = FfmpegDecoder::new(Codec::H264, DecoderBackend::Software).unwrap();
    let mut seen = 0;
    for index in 0..3i64 {
        let mut frame = AVFrame::new();
        frame.set_format(ffi::AV_PIX_FMT_YUV420P);
        frame.set_width(w);
        frame.set_height(h);
        frame.alloc_buffer().unwrap();
        let linesize = *frame.linesize_mut();
        let data = *frame.data_mut();
        for (plane, rows) in [(0usize, h), (1, h / 2), (2, h / 2)] {
            for row in 0..rows as usize {
                let line = unsafe {
                    std::slice::from_raw_parts_mut(
                        data[plane].add(row * linesize[plane] as usize),
                        linesize[plane] as usize,
                    )
                };
                for (x, px) in line.iter_mut().enumerate() {
                    *px = ((x + row + index as usize * 7) % 200) as u8 + 16;
                }
            }
        }
        frame.set_pts(index);
        ctx.send_frame(Some(&frame)).unwrap();
        while let Ok(packet) = ctx.receive_packet() {
            let (_, _, data) = read_packet(&packet);
            let ranges = crate::slices::split_slices(Codec::H264, &data);
            assert_eq!(ranges.len(), 4, "four slices per frame");
            let slices: Vec<EncodedSlice> = ranges
                .iter()
                .enumerate()
                .map(|(i, range)| EncodedSlice {
                    frame_id: index as u64,
                    index: i as u8,
                    count: 4,
                    keyframe: index == 0,
                    data: data[range.clone()].to_vec(),
                })
                .collect();
            for slice in &slices[1..] {
                assert!(
                    slice.data.starts_with(&[0, 0, 0, 1]) || slice.data.starts_with(&[0, 0, 1]),
                    "each slice starts with its start code"
                );
            }
            let image = crate::Decoder::decode(&mut decoder, &slices)
                .unwrap()
                .expect("image");
            assert_eq!((image.width, image.height), (w as u32, h as u32));
            seen += 1;
        }
    }
    assert!(seen >= 1, "libopenh264 delivered frames");
}

#[cfg(unix)]
#[test]
fn software_encoders_refuse_gpu_images_with_a_clear_error() {
    use crate::gpu::{DRM_FORMAT_XRGB8888, DmaBufImage, DmaBufPlane};
    use crate::{CodecError, GpuImage, GpuInput, RawFrame};

    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap();
    encoder
        .configure(&EncoderConfig {
            width: 256,
            height: 256,
            ..config(Codec::Av1)
        })
        .unwrap();
    assert_eq!(encoder.gpu_input(), GpuInput::None);
    let file = std::fs::File::open("/dev/null").unwrap();
    let image = GpuImage::DmaBuf(std::sync::Arc::new(DmaBufImage {
        planes: vec![DmaBufPlane {
            fd: file.into(),
            offset: 0,
            stride: 1024,
        }],
        modifier: crate::gpu::DRM_FORMAT_MOD_LINEAR,
        fourcc: DRM_FORMAT_XRGB8888,
        width: 256,
        height: 256,
        keepalive: None,
    }));
    let err = encoder
        .encode(&RawFrame::gpu(1, (256, 256), image))
        .unwrap_err();
    assert!(
        matches!(err, CodecError::GpuImport(_)),
        "the session moves capture to the CPU on this error: {err}"
    );
    let text = err.to_string();
    assert!(text.contains("DMA-BUF"), "{text}");
    assert!(!encoder.zero_copy());
    assert!(
        encoder.gpu_note().is_some(),
        "records why there is no zero-copy path"
    );
    let frame = test_pattern(256, 2);
    assert!(encoder.encode(&frame).is_ok());
    assert_eq!(encoder.cpu_copies(), 1, "colour conversion on the CPU");
}
