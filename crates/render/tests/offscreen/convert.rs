use coroom_render::Presenter;

use crate::frames::{assert_close, flat_frame, flat_i444, flat_nv12, pixel, presenter, rgb_to_yuv};

#[test]
fn flat_i420_frames_convert_to_the_expected_rgb() {
    let Some(mut presenter) = presenter(64, 64) else {
        return;
    };
    eprintln!("adapter: {}", presenter.adapter());
    for rgb in [
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [255, 255, 255],
        [0, 0, 0],
        [128, 128, 128],
        [200, 100, 50],
        [30, 160, 220],
    ] {
        presenter
            .present(&flat_frame(64, 64, rgb_to_yuv(rgb)))
            .unwrap();
        let pixels = presenter.read_pixels().unwrap();
        for (x, y) in [(0, 0), (31, 31), (63, 63), (10, 50)] {
            assert_close(
                pixel(&pixels, 64, x, y),
                rgb,
                &format!("{rgb:?} at ({x}, {y})"),
            );
        }
    }
}

#[test]
fn flat_nv12_frames_convert_like_i420() {
    let Some(mut presenter) = presenter(64, 64) else {
        return;
    };
    for rgb in [
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [200, 100, 50],
        [30, 160, 220],
    ] {
        presenter
            .present(&flat_nv12(64, 64, rgb_to_yuv(rgb)))
            .unwrap();
        let pixels = presenter.read_pixels().unwrap();
        for (x, y) in [(0, 0), (31, 31), (63, 63)] {
            assert_close(pixel(&pixels, 64, x, y), rgb, &format!("NV12 {rgb:?}"));
        }
        presenter
            .present(&flat_frame(64, 64, rgb_to_yuv(rgb)))
            .unwrap();
        let pixels = presenter.read_pixels().unwrap();
        assert_close(pixel(&pixels, 64, 10, 10), rgb, &format!("I420 {rgb:?}"));
    }
}

#[test]
fn flat_i444_frames_convert_like_i420() {
    let Some(mut presenter) = presenter(32, 32) else {
        return;
    };
    for rgb in [[255, 0, 0], [0, 0, 255], [200, 100, 50]] {
        presenter
            .present(&flat_i444(32, 32, rgb_to_yuv(rgb)))
            .unwrap();
        let pixels = presenter.read_pixels().unwrap();
        assert_close(pixel(&pixels, 32, 7, 21), rgb, &format!("I444 {rgb:?}"));
    }
}
