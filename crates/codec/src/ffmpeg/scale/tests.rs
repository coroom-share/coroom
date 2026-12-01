use super::*;
use crate::convert::{bgra_to_i420, bgra_to_nv12_planes};
use crate::{ColorSpace, PixelFormat};

fn solid(width: u32, height: u32, [b, g, r]: [u8; 3]) -> RawFrame {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..width * height {
        data.extend_from_slice(&[b, g, r, 255]);
    }
    RawFrame::cpu(1, (width, height), PixelFormat::Bgra, width * 4, data)
}

fn cpu_frame(format: ffi::AVPixelFormat, (width, height): (u32, u32), hdr: bool) -> AVFrame {
    let mut frame = AVFrame::new();
    frame.set_format(format);
    frame.set_width(width as i32);
    frame.set_height(height as i32);
    frame.alloc_buffer().unwrap();
    tag_color(&mut frame, hdr, false);
    frame
}

fn plane(frame: &AVFrame, index: usize, rows: usize) -> Vec<u8> {
    let stride = frame.linesize[index] as usize;
    unsafe { std::slice::from_raw_parts(frame.data[index], stride * rows) }.to_vec()
}

#[test]
fn bgra_is_reduced_and_converted_with_bt709_limited_range() {
    for color in [[200u8, 30, 60], [16, 240, 100], [255, 255, 255], [0, 0, 0]] {
        let source = solid(64, 32, color);
        let mut expected_y = vec![0u8; 32 * 16];
        let mut expected_uv = vec![0u8; 32 * 8];
        bgra_to_nv12_planes(
            &solid(32, 16, color),
            [(&mut expected_y, 32), (&mut expected_uv, 32)],
        )
        .unwrap();
        let mut scaler = Scaler::new().unwrap();
        let mut dst = cpu_frame(ffi::AV_PIX_FMT_NV12, (32, 16), false);
        scaler.scale(&source, &mut dst).unwrap();
        let y = plane(&dst, 0, 16);
        let uv = plane(&dst, 1, 8);
        let stride = dst.linesize[0] as usize;
        for row in 0..16 {
            for x in 0..32 {
                let got = y[row * stride + x];
                let want = expected_y[row * 32 + x];
                assert!(got.abs_diff(want) <= 2, "{color:?}: Y {got} versus {want}");
            }
        }
        let stride = dst.linesize[1] as usize;
        for row in 0..8 {
            for x in 0..32 {
                let got = uv[row * stride + x];
                let want = expected_uv[row * 32 + x];
                assert!(got.abs_diff(want) <= 2, "{color:?}: UV {got} versus {want}");
            }
        }
        let last = scaler.last().expect("measured cost");
        assert_eq!((last.from, last.to), ((64, 32), (32, 16)));
        assert!(scaler.src.data[0].is_null(), "the view keeps no pointers");
    }
}

#[test]
fn i420_is_reduced_by_averaging() {
    let (w, h) = (64u32, 8u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..h {
        for x in 0..w {
            let v = (x * 4) as u8;
            data.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let source = bgra_to_i420(&RawFrame::cpu(1, (w, h), PixelFormat::Bgra, w * 4, data)).unwrap();
    let mut scaler = Scaler::new().unwrap();
    let mut dst = cpu_frame(ffi::AV_PIX_FMT_YUV420P, (32, 4), false);
    scaler.scale(&source, &mut dst).unwrap();
    let (sy, _, _) = source.i420_planes().unwrap();
    let y = plane(&dst, 0, 4);
    let stride = dst.linesize[0] as usize;
    for x in 0..32usize {
        let want = (u16::from(sy[2 * x]) + u16::from(sy[2 * x + 1])).div_ceil(2) as u8;
        let got = y[x];
        assert!(got.abs_diff(want) <= 2, "x={x}: {got} versus {want}");
        assert_eq!(y[2 * stride + x], got, "all rows equal");
    }
    let mut smaller = cpu_frame(ffi::AV_PIX_FMT_YUV420P, (16, 2), false);
    scaler.scale(&source, &mut smaller).unwrap();
    assert_eq!(scaler.last().map(|s| s.to), Some((16, 2)));
}

#[test]
fn p010_is_reduced_keeping_ten_bits() {
    let (w, h) = (16u32, 8u32);
    let mut data = Vec::new();
    let word = |v: u16| (v << 6).to_le_bytes();
    for _ in 0..h {
        for _ in 0..w {
            data.extend_from_slice(&word(900));
        }
    }
    for _ in 0..h / 2 {
        for _ in 0..w / 2 {
            data.extend_from_slice(&word(300));
            data.extend_from_slice(&word(700));
        }
    }
    let source =
        RawFrame::cpu(1, (w, h), PixelFormat::P010, w * 2, data).with_color(ColorSpace::HDR10);
    let mut scaler = Scaler::new().unwrap();
    let mut dst = cpu_frame(ffi::AV_PIX_FMT_P010LE, (8, 4), true);
    scaler.scale(&source, &mut dst).unwrap();
    let y = plane(&dst, 0, 4);
    let uv = plane(&dst, 1, 2);
    let read = |p: &[u8], at: usize| u16::from_le_bytes([p[at], p[at + 1]]) >> 6;
    assert!((read(&y, 0) as i32 - 900).abs() <= 2, "{}", read(&y, 0));
    assert!((read(&uv, 0) as i32 - 300).abs() <= 2, "{}", read(&uv, 0));
    assert!((read(&uv, 2) as i32 - 700).abs() <= 2, "{}", read(&uv, 2));
}

#[test]
fn the_i420_reducer_hands_out_planes_of_the_requested_size() {
    let mut reducer = I420Reducer::new().unwrap();
    let planes = reducer
        .reduce(&solid(64, 32, [200, 30, 60]), (32, 16))
        .unwrap();
    assert!(planes.y_stride >= 32 && planes.chroma_stride >= 16);
    assert_eq!(planes.y.len(), planes.y_stride * 16);
    assert_eq!(planes.u.len(), planes.chroma_stride * 8);
    let reference = bgra_to_i420(&solid(32, 16, [200, 30, 60])).unwrap();
    let (y, u, v) = reference.i420_planes().unwrap();
    assert!(planes.y[0].abs_diff(y[0]) <= 2);
    assert!(planes.u[0].abs_diff(u[0]) <= 2);
    assert!(planes.v[0].abs_diff(v[0]) <= 2);
    assert_eq!((planes.scale.from, planes.scale.to), ((64, 32), (32, 16)));
}

#[test]
fn a_4k_frame_is_reduced_to_1080p_and_the_cost_is_measured() {
    let (w, h) = (3840u32, 2160u32);
    let mut data = vec![0u8; (w * h * 4) as usize];
    for (i, px) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *px = [
            (i % 251) as u8,
            (i / 7 % 241) as u8,
            (i / 13 % 233) as u8,
            255,
        ];
    }
    let source = RawFrame::cpu(1, (w, h), PixelFormat::Bgra, w * 4, data);
    let mut scaler = Scaler::new().unwrap();
    let mut dst = cpu_frame(ffi::AV_PIX_FMT_NV12, (1920, 1080), false);
    let mut costs = Vec::new();
    for _ in 0..5 {
        scaler.scale(&source, &mut dst).unwrap();
        costs.push(scaler.last().unwrap().took.as_secs_f64() * 1000.0);
    }
    println!("CPU scaling 3840×2160 BGRA → 1920×1080 NV12, in ms: {costs:.2?}");
    assert_eq!(scaler.last().map(|s| s.to), Some((1920, 1080)));
    assert!(costs.iter().all(|ms| *ms < 1000.0));
}

#[test]
fn gpu_and_float_frames_are_refused() {
    let mut scaler = Scaler::new().unwrap();
    let mut dst = cpu_frame(ffi::AV_PIX_FMT_NV12, (8, 8), false);
    let float = RawFrame::cpu(
        1,
        (16, 16),
        PixelFormat::Rgba16F,
        16 * 8,
        vec![0; 16 * 16 * 8],
    );
    assert!(scaler.scale(&float, &mut dst).is_err());
    let short = RawFrame::cpu(1, (16, 16), PixelFormat::Bgra, 16 * 4, vec![0; 16]);
    assert!(scaler.scale(&short, &mut dst).is_err());
    assert_eq!(scaler.last(), None);
}
