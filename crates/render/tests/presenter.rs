use std::sync::Arc;

use coroom_render::{
    ColorInfo, CursorImage, CursorOverlay, NullPresenter, PresentFrame, PresentImage, PresentMode,
    Presenter, layer, offscreen, wgpu,
};

fn assert_send<T: Send + ?Sized>() {}

#[test]
fn presenter_is_send_and_object_safe() {
    assert_send::<dyn Presenter>();
    assert_send::<offscreen::OffscreenPresenter>();
    assert_send::<layer::VideoLayer>();
    assert_send::<wgpu::GpuContext>();
    let mut presenter: Box<dyn Presenter> = Box::new(NullPresenter::new());
    assert_eq!(presenter.present_mode(), PresentMode::Immediate);
    let frame = PresentFrame {
        frame_id: 1,
        width: 2,
        height: 2,
        image: PresentImage::I420 {
            y: vec![16; 4],
            u: vec![128],
            v: vec![128],
            y_stride: 2,
            uv_stride: 1,
        },
        color: ColorInfo::SDR,
    };
    assert_eq!(presenter.present(&frame), Ok(()));
    assert_eq!(presenter.cpu_copies(), 0);
    let gpu = PresentFrame {
        image: PresentImage::Gpu,
        ..frame.clone()
    };
    assert_eq!(
        presenter.present(&gpu),
        Ok(()),
        "without a window everything is accepted"
    );
    presenter.set_cursor(CursorOverlay {
        x: 1,
        y: 1,
        visible: true,
    });
}

#[test]
fn cursor_images_are_validated() {
    let mut image = CursorImage {
        id: 1,
        width: 2,
        height: 2,
        hotspot_x: 0,
        hotspot_y: 0,
        rgba: vec![255; 16],
    };
    assert!(image.is_valid());
    image.rgba.pop();
    assert!(!image.is_valid());
    let mut presenter = NullPresenter::new();
    presenter.set_cursor_image(Some(Arc::new(image)));
    assert!(presenter.cursor_image().is_some());
}

#[test]
fn null_presenter_counts_frames() {
    let mut presenter = NullPresenter::new();
    let frame = PresentFrame {
        frame_id: 9,
        width: 2,
        height: 2,
        image: PresentImage::I420 {
            y: vec![16; 4],
            u: vec![128],
            v: vec![128],
            y_stride: 2,
            uv_stride: 1,
        },
        color: ColorInfo::SDR,
    };
    presenter.present(&frame).unwrap();
    presenter.present(&frame).unwrap();
    assert_eq!(presenter.presented(), 2);
    assert_eq!(presenter.last_frame_id(), Some(9));
}
