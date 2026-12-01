use rsmpeg::avcodec::{AVCodec, AVCodecContext};
use rsmpeg::ffi;

use super::super::rate::{CeilingWindow, next_trim};
use super::super::rate_control::read_rate_control;
use super::super::{CEILING_RECOVER_SECONDS, MIN_CEILING_TRIM, RateControl};
use crate::ffmpeg::open_codec;

#[test]
fn an_encoder_over_its_ceiling_gets_a_lower_target_until_it_fits() {
    let budget = 1000.0;
    let second = |bytes: u64, late: u32| CeilingWindow {
        bytes,
        frames: 60,
        late,
        largest: 0,
    };
    let (trim, fits) = next_trim(1.0, 0, &second(120_000, 0), budget);
    assert!((trim - 0.5).abs() < 1e-9 && fits == 0, "{trim}");
    let (trim, _) = next_trim(1.0, 0, &second(60_000, 10), budget);
    assert!((trim - 0.9).abs() < 1e-9, "{trim}");
    let mut trim = 1.0;
    for _ in 0..20 {
        trim = next_trim(trim, 0, &second(600_000, 60), budget).0;
    }
    assert!((trim - MIN_CEILING_TRIM).abs() < 1e-9, "{trim}");
    assert_eq!(next_trim(0.8, 3, &second(60_000, 2), budget), (0.8, 0));
    let (mut trim, mut fits) = (MIN_CEILING_TRIM, 0);
    for _ in 0..CEILING_RECOVER_SECONDS {
        (trim, fits) = next_trim(trim, fits, &second(40_000, 0), budget);
    }
    assert!(
        (trim - MIN_CEILING_TRIM).abs() < 1e-9,
        "with little headroom it stays: {trim}"
    );
    for _ in 0..CEILING_RECOVER_SECONDS {
        (trim, fits) = next_trim(trim, fits, &second(20_000, 0), budget);
    }
    assert!((trim - 1.0).abs() < 1e-9 && fits == 0, "{trim}");
}

#[test]
fn rate_control_is_read_back_from_the_open_context() {
    let Some(codec) = AVCodec::find_encoder_by_name(c"libopenh264") else {
        eprintln!("WARNING: this FFmpeg build has no libopenh264; skipping");
        return;
    };
    let mut ctx = AVCodecContext::new(&codec);
    ctx.set_width(320);
    ctx.set_height(192);
    ctx.set_time_base(ffi::AVRational { num: 1, den: 30 });
    ctx.set_pix_fmt(ffi::AV_PIX_FMT_YUV420P);
    let options = vec![
        ("b", "1000000".to_owned()),
        ("maxrate", "1000000".to_owned()),
        ("bufsize", "33333".to_owned()),
        ("rc", "cbr".to_owned()),
    ];
    let unused = open_codec(&mut ctx, &options).unwrap();
    assert_eq!(unused, vec!["rc".to_owned()]);
    let rc = read_rate_control(&ctx, &options, &unused);
    assert_eq!(rc.bit_rate, 1_000_000);
    assert_eq!(rc.max_rate, 1_000_000);
    assert_eq!(rc.buffer_bits, 33_333);
    assert_eq!(
        rc.mode, None,
        "libopenh264 has no `rc`: it counts as unused"
    );
    assert_eq!(rc.to_string(), "rate 1000 kbit/s, VBV 33 kbit");
    let vulkan_like = RateControl {
        mode: Some("cbr".into()),
        ..rc
    };
    assert_eq!(vulkan_like.to_string(), "CBR 1000 kbit/s, VBV 33 kbit");
    let none = RateControl {
        bit_rate: 0,
        max_rate: 0,
        buffer_bits: 0,
        mode: None,
    };
    assert!(none.to_string().contains("fixed QP"));
}
