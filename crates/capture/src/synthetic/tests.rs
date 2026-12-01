use super::SyntheticCapturer;
use super::hdr::{HDR_BLOCK_SCRGB, half_bits, hdr_table};
use crate::{CaptureOptions, Capturer, FramePixels};

#[test]
fn hdr_frames_are_half_float_with_a_bright_block() {
    let mut capturer = SyntheticCapturer::new(64, 48, 120);
    let options = CaptureOptions {
        max_fps: 120,
        hdr: true,
        max_size: None,
    };
    assert_eq!(capturer.set_options(options), options);
    let target = capturer.targets().unwrap().remove(0);
    capturer.start(&target).unwrap();
    let frame = capturer.next_frame().unwrap();
    let FramePixels::Rgba16F { data, stride } = frame.pixels else {
        panic!("expected floating-point RGBA");
    };
    assert_eq!(stride, 64 * 8);
    assert_eq!(data.len(), 64 * 48 * 8);
    let side = 48 / 6;
    let (bx, by) = capturer.block_position(0, side);
    let at = (by * 64 + bx) * 8;
    let red = u16::from_le_bytes([data[at], data[at + 1]]);
    assert_eq!(red, half_bits(HDR_BLOCK_SCRGB), "block at 1000 nits");
    assert_eq!(half_bits(1.0), 0x3c00);
    assert_eq!(half_bits(12.5), 0x4a40);
    assert_eq!(hdr_table()[0], 0);
    assert_eq!(hdr_table()[255], half_bits(203.0 / 80.0));
}
