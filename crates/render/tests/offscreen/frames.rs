use coroom_render::color::{ColorInfo, OutputMode, apply, output, yuv_to_rgb};
use coroom_render::offscreen::OffscreenPresenter;
use coroom_render::{PresentFrame, PresentImage};

pub fn rgb_to_yuv([r, g, b]: [u8; 3]) -> [u8; 3] {
    let (r, g, b) = (f64::from(r), f64::from(g), f64::from(b));
    let (kr, kb) = (0.2126, 0.0722);
    let luma = kr * r + (1.0 - kr - kb) * g + kb * b;
    let y = 16.0 + 219.0 * luma / 255.0;
    let u = 128.0 + 224.0 * (b - luma) / (2.0 * (1.0 - kb)) / 255.0;
    let v = 128.0 + 224.0 * (r - luma) / (2.0 * (1.0 - kr)) / 255.0;
    [y.round() as u8, u.round() as u8, v.round() as u8]
}

fn frame(width: u32, height: u32, image: PresentImage, color: ColorInfo) -> PresentFrame {
    PresentFrame {
        frame_id: 1,
        width,
        height,
        image,
        color,
    }
}

pub fn flat_frame(width: u32, height: u32, [y, u, v]: [u8; 3]) -> PresentFrame {
    let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
    let image = PresentImage::I420 {
        y: vec![y; (width * height) as usize],
        u: vec![u; (cw * ch) as usize],
        v: vec![v; (cw * ch) as usize],
        y_stride: width,
        uv_stride: cw,
    };
    frame(width, height, image, ColorInfo::SDR)
}

pub fn flat_nv12(width: u32, height: u32, [y, u, v]: [u8; 3]) -> PresentFrame {
    let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
    let image = PresentImage::Nv12 {
        y: vec![y; (width * height) as usize],
        uv: [u, v].repeat((cw * ch) as usize),
        y_stride: width,
        uv_stride: 2 * cw,
    };
    frame(width, height, image, ColorInfo::SDR)
}

pub fn flat_i444(width: u32, height: u32, [y, u, v]: [u8; 3]) -> PresentFrame {
    let n = (width * height) as usize;
    let image = PresentImage::I444 {
        y: vec![y; n],
        u: vec![u; n],
        v: vec![v; n],
        y_stride: width,
        uv_stride: width,
    };
    frame(width, height, image, ColorInfo::SDR)
}

pub fn flat_p010(width: u32, height: u32, [y, u, v]: [u16; 3]) -> PresentFrame {
    let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
    let word = |code: u16| (code << 6).to_le_bytes();
    let image = PresentImage::P010 {
        y: word(y).repeat((width * height) as usize),
        uv: [word(u), word(v)].concat().repeat((cw * ch) as usize),
        y_stride: 2 * width,
        uv_stride: 4 * cw,
    };
    frame(width, height, image, ColorInfo::HDR10)
}

pub fn expected_p010(codes: [u16; 3], mode: OutputMode) -> [f32; 3] {
    let m = yuv_to_rgb(ColorInfo::HDR10, 10, 65535.0 / 64.0);
    let sample = codes.map(|c| f32::from(c << 6) / 65535.0);
    output(apply(&m, sample), ColorInfo::HDR10, mode)
}

pub fn presenter(width: u32, height: u32) -> Option<OffscreenPresenter> {
    match OffscreenPresenter::new(width, height) {
        Ok(presenter) => Some(presenter),
        Err(err) => {
            eprintln!("WARNING: render test skipped, no graphics adapter ({err})");
            None
        }
    }
}

pub fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let at = ((y * width + x) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

pub fn assert_close(actual: [u8; 3], expected: [u8; 3], what: &str) {
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (i16::from(*a) - i16::from(e)).abs() <= 3,
            "{what}: {actual:?}, expected {expected:?} ±3"
        );
    }
}
