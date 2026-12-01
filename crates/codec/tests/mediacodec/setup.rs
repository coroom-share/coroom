use coroom_codec::mediacodec::info::{MIME_AV1, MIME_H264, MIME_HEVC};
use coroom_codec::mediacodec::{AndroidSetup, SurfaceSlot};
use coroom_codec::{Codec, CodecError, DecodeLimits, DecoderBackend, VideoFormat};

use crate::info;

fn phone() -> AndroidSetup {
    let mut av1 = info("c2.example.av1.decoder", MIME_AV1);
    av1.max_width = 1920;
    av1.max_height = 1080;
    av1.max_fps = 120;
    av1.main10 = true;
    let mut hevc = info("c2.example.hevc.decoder", MIME_HEVC);
    hevc.achievable_fps = Some(90.0);
    hevc.max_fps = 120;
    let avc = info("c2.example.avc.decoder", MIME_H264);
    AndroidSetup::new(vec![avc, hevc, av1], SurfaceSlot::new())
}

#[test]
fn the_setup_reports_codecs_formats_and_limits() {
    let setup = phone();
    assert_eq!(setup.codecs(), vec![Codec::Av1, Codec::Hevc, Codec::H264]);
    assert!(setup.supports(Codec::Av1, VideoFormat::HDR10_420));
    assert!(!setup.supports(Codec::Hevc, VideoFormat::HDR10_420));
    assert_eq!(
        setup.limits_for(Codec::Hevc),
        Some(DecodeLimits {
            max_width: 3840,
            max_height: 2160,
            max_fps: 90
        })
    );
    assert_eq!(
        setup.limits_among(&setup.codecs()),
        Some(DecodeLimits {
            max_width: 1920,
            max_height: 1080,
            max_fps: 60
        })
    );
    assert_eq!(setup.limits_among(&[]), None);
}

#[test]
fn opening_off_android_says_the_backend_is_missing() {
    let setup = phone();
    assert_eq!(
        setup.open(Codec::Av1, VideoFormat::SDR_420, None).err(),
        Some(CodecError::DecoderUnavailable(DecoderBackend::MediaCodec))
    );
    assert!(matches!(
        setup.open(Codec::Hevc, VideoFormat::HDR10_420, None),
        Err(CodecError::Unsupported(_))
    ));
    let empty = AndroidSetup::new(Vec::new(), SurfaceSlot::new());
    assert!(empty.codecs().is_empty());
    assert_eq!(
        empty.open(Codec::H264, VideoFormat::SDR_420, None).err(),
        Some(CodecError::DecoderUnavailable(DecoderBackend::MediaCodec))
    );
}
