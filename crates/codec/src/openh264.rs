use ::openh264::OpenH264API;
use ::openh264::encoder::{
    BitRate, Complexity, Encoder as H264Encoder, EncoderConfig as H264Config, FrameRate,
    IntraFramePeriod, RateControlMode, SpsPpsStrategy, UsageType, VuiConfig,
};
use ::openh264::formats::YUVSource;

use crate::convert::bgra_to_i420_into;
use crate::{CodecError, EncoderConfig, PixelFormat, RawFrame};

mod decoder;
mod encoder;

pub use decoder::OpenH264Decoder;
pub use encoder::OpenH264Encoder;

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
mod requires_nasm {
    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn WelsSampleSad16x16_sse2(a: *mut u8, a_stride: i32, b: *mut u8, b_stride: i32) -> i32;
    }

    #[used]
    static OPENH264_NEEDS_NASM: unsafe extern "C" fn(*mut u8, i32, *mut u8, i32) -> i32 =
        WelsSampleSad16x16_sse2;
}

const NAL_IDR: u8 = 5;

const MAX_THREADS: usize = 4;

const MAX_SLICE_BYTES: u32 = 16_000;

struct I420View<'a> {
    width: usize,
    height: usize,
    y_stride: usize,
    chroma_stride: usize,
    y: &'a [u8],
    u: &'a [u8],
    v: &'a [u8],
}

impl YUVSource for I420View<'_> {
    fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn strides(&self) -> (usize, usize, usize) {
        (self.y_stride, self.chroma_stride, self.chroma_stride)
    }

    fn y(&self) -> &[u8] {
        self.y
    }

    fn u(&self) -> &[u8] {
        self.u
    }

    fn v(&self) -> &[u8] {
        self.v
    }
}

fn backend(err: ::openh264::Error) -> CodecError {
    CodecError::Backend(format!("OpenH264: {err}"))
}

pub fn contains_idr(annex_b: &[u8]) -> bool {
    ::openh264::nal_units(annex_b).any(|nal| {
        let header = nal.iter().skip_while(|&&byte| byte == 0).nth(1);
        header.is_some_and(|byte| byte & 0x1F == NAL_IDR)
    })
}

fn build(config: &EncoderConfig) -> Result<H264Encoder, CodecError> {
    let bitrate_bps = config.bitrate_kbps.saturating_mul(1000);
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(MAX_THREADS) as u16;
    let settings = H264Config::new()
        .usage_type(UsageType::ScreenContentRealTime)
        .rate_control_mode(RateControlMode::Bitrate)
        .bitrate(BitRate::from_bps(bitrate_bps))
        .max_frame_rate(FrameRate::from_hz(config.fps as f32))
        .skip_frames(true)
        .num_threads(threads)
        .max_slice_len(MAX_SLICE_BYTES)
        .sps_pps_strategy(SpsPpsStrategy::ConstantId)
        .intra_frame_period(IntraFramePeriod::from_num_frames(0))
        .complexity(Complexity::Low)
        .adaptive_quantization(false)
        .scene_change_detect(true)
        .background_detection(false)
        .vui(VuiConfig::bt709());
    H264Encoder::with_api_config(OpenH264API::from_source(), settings).map_err(backend)
}

fn i420_view<'a>(
    frame: &'a RawFrame,
    scratch: &'a mut Vec<u8>,
    (cw, ch): (usize, usize),
) -> Result<I420View<'a>, CodecError> {
    let (y_stride, data): (usize, &[u8]) = match frame.format {
        PixelFormat::Bgra => {
            bgra_to_i420_into(frame, scratch)?;
            (frame.width as usize, scratch.as_slice())
        }
        _ => (frame.stride as usize, frame.data.as_slice()),
    };
    let y_len = y_stride * frame.height as usize;
    let c_len = cw * ch;
    if y_stride < frame.width as usize || data.len() < y_len + 2 * c_len {
        return Err(CodecError::Unsupported(format!(
            "I420 buffer of {} bytes too short for {}×{}",
            data.len(),
            frame.width,
            frame.height
        )));
    }
    Ok(I420View {
        width: frame.width as usize,
        height: frame.height as usize,
        y_stride,
        chroma_stride: cw,
        y: &data[..y_len],
        u: &data[y_len..y_len + c_len],
        v: &data[y_len + c_len..y_len + 2 * c_len],
    })
}
