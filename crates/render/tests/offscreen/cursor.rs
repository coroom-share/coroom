use std::sync::Arc;

use coroom_render::{CursorImage, CursorOverlay, Presenter};

use crate::frames::{assert_close, flat_frame, pixel, presenter, rgb_to_yuv};

#[test]
fn the_cursor_shape_is_drawn_at_its_hotspot() {
    let Some(mut presenter) = presenter(64, 64) else {
        return;
    };
    let mut rgba = Vec::new();
    for _ in 0..4 {
        rgba.extend_from_slice(&[255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    presenter.set_cursor_image(Some(Arc::new(CursorImage {
        id: 7,
        width: 4,
        height: 4,
        hotspot_x: 1,
        hotspot_y: 1,
        rgba,
    })));
    presenter.set_cursor(CursorOverlay {
        x: 20,
        y: 30,
        visible: true,
    });
    presenter
        .present(&flat_frame(64, 64, rgb_to_yuv([0, 0, 255])))
        .unwrap();
    let pixels = presenter.read_pixels().unwrap();
    assert_close(pixel(&pixels, 64, 19, 29), [255, 0, 0], "shape corner");
    assert_close(pixel(&pixels, 64, 20, 32), [255, 0, 0], "opaque interior");
    assert_close(pixel(&pixels, 64, 21, 30), [0, 0, 255], "transparent part");
    assert_close(pixel(&pixels, 64, 18, 30), [0, 0, 255], "outside the shape");
    assert_close(pixel(&pixels, 64, 20, 34), [0, 0, 255], "below the shape");
    presenter.set_cursor_image(None);
    presenter
        .present(&flat_frame(64, 64, rgb_to_yuv([0, 0, 255])))
        .unwrap();
    let pixels = presenter.read_pixels().unwrap();
    assert_close(
        pixel(&pixels, 64, 20, 30),
        [255, 255, 255],
        "fallback square",
    );
}

#[test]
fn letterboxing_and_cursor() {
    let Some(mut presenter) = presenter(64, 64) else {
        return;
    };
    presenter.set_cursor(CursorOverlay {
        x: 48,
        y: 16,
        visible: true,
    });
    presenter
        .present(&flat_frame(64, 32, rgb_to_yuv([0, 0, 255])))
        .unwrap();
    let pixels = presenter.read_pixels().unwrap();
    assert_close(pixel(&pixels, 64, 5, 5), [0, 0, 0], "top band");
    assert_close(pixel(&pixels, 64, 5, 60), [0, 0, 0], "bottom band");
    assert_close(pixel(&pixels, 64, 5, 32), [0, 0, 255], "video");
    assert_close(pixel(&pixels, 64, 48, 32), [255, 255, 255], "cursor");
    assert_close(pixel(&pixels, 64, 44, 28), [255, 255, 255], "cursor edge");
    assert_close(
        pixel(&pixels, 64, 40, 32),
        [0, 0, 255],
        "outside the cursor",
    );
}
