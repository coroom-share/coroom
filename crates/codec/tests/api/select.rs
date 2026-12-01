use coroom_codec::select::{create_decoder_with, gpu_input_for};
use coroom_codec::{
    Backend, Codec, CodecError, DecodeOutput, DecoderBackend, DecoderSet, EncoderConfig,
    EncoderSet, GpuInput, VideoFormat,
};

fn config(codec: Codec) -> EncoderConfig {
    EncoderConfig {
        codec,
        width: 320,
        height: 180,
        fps: 30,
        bitrate_kbps: 1_000,
        slices: 1,
        format: VideoFormat::SDR_420,
    }
}

#[test]
fn gpu_input_follows_the_preferred_hardware_backend() {
    assert_eq!(EncoderSet::openh264().gpu_input(), GpuInput::None);
    assert_eq!(gpu_input_for(Backend::Software), GpuInput::None);
    let nvenc = gpu_input_for(Backend::Nvenc);
    assert_eq!(nvenc == GpuInput::D3D11, cfg!(windows), "{nvenc:?}");
    let set = DecoderSet::openh264().with_output(DecodeOutput::Gpu { vulkan: None });
    assert!(set.output().is_gpu() != coroom_codec::gpu::zero_copy_disabled());
    assert_eq!(
        set.open(Codec::H264).unwrap().cpu_copies(),
        1,
        "OpenH264 copies to CPU"
    );
}

#[test]
fn sets_filter_and_open_the_best_backend() {
    let set = EncoderSet::new([
        (Codec::H264, Backend::Software),
        (Codec::H264, Backend::Nvenc),
        (Codec::Av1, Backend::Software),
    ]);
    assert_eq!(set.codecs(), vec![Codec::Av1, Codec::H264]);
    let h264 = set.clone().only_codec(Some(Codec::H264));
    assert_eq!(
        h264.available(),
        &[
            (Codec::H264, Backend::Nvenc),
            (Codec::H264, Backend::Software)
        ]
    );
    let encoder = h264.open(&config(Codec::H264)).unwrap();
    assert_eq!(encoder.codec(), Codec::H264);
    assert!(set.clone().only_backend(Some(Backend::Amf)).is_empty());
    assert!(EncoderSet::new([]).open(&config(Codec::Hevc)).is_err());

    let decoders = DecoderSet::openh264();
    assert_eq!(decoders.open(Codec::H264).unwrap().codec(), Codec::H264);
    assert!(decoders.open(Codec::Av1).is_err());
    let without = decoders.without(&[(Codec::H264, DecoderBackend::Software)]);
    assert!(without.is_empty());
    assert!(without.open(Codec::H264).is_err());
}

#[test]
fn software_h264_decodes_on_the_cpu_whatever_output_is_asked() {
    let gpu = DecodeOutput::Gpu { vulkan: None };
    let decoder = create_decoder_with(Codec::H264, DecoderBackend::Software, &gpu).unwrap();
    assert_eq!(decoder.codec(), Codec::H264);
    assert!(matches!(
        create_decoder_with(Codec::Av1, DecoderBackend::MediaCodec, &gpu),
        Err(CodecError::DecoderUnavailable(DecoderBackend::MediaCodec))
    ));
}

#[cfg(all(feature = "mediacodec", not(target_os = "android")))]
#[test]
fn the_android_set_announces_only_hardware_decoders() {
    use coroom_codec::DecodeLimits;
    use coroom_codec::mediacodec::info::{MIME_AV1, MIME_H264, MIME_HEVC};
    use coroom_codec::mediacodec::{AndroidDecoderInfo, SurfaceSlot};
    use coroom_codec::select::create_decoder;
    let info = |name: &str, mime: &str, max: (u32, u32, u32)| AndroidDecoderInfo {
        name: name.to_owned(),
        mime: mime.to_owned(),
        hardware: true,
        secure_required: false,
        low_latency: false,
        adaptive_playback: false,
        max_width: max.0,
        max_height: max.1,
        max_fps: max.2,
        achievable_fps: None,
        main10: false,
        yuv444: false,
    };
    let mut av1 = info("c2.example.av1.decoder", MIME_AV1, (1920, 1080, 120));
    av1.main10 = true;
    let mut software = info("c2.android.hevc.decoder", MIME_HEVC, (3840, 2160, 60));
    software.hardware = false;
    let avc = info("c2.example.avc.decoder", MIME_H264, (3840, 2160, 60));
    let slot = SurfaceSlot::new();
    let set = DecoderSet::android(vec![software, avc, av1], slot.clone());
    assert_eq!(
        set.available(),
        &[
            (Codec::Av1, DecoderBackend::MediaCodec),
            (Codec::H264, DecoderBackend::MediaCodec)
        ]
    );
    assert!(set.output().is_gpu());
    assert!(
        set.android_setup()
            .is_some_and(|setup| setup.slot().same(&slot))
    );
    assert!(set.supports(Codec::Av1, VideoFormat::HDR10_420));
    assert!(!set.supports(Codec::H264, VideoFormat::HDR10_420));
    assert!(!set.supports(Codec::Hevc, VideoFormat::SDR_420));
    let limits = |w, h, fps| DecodeLimits {
        max_width: w,
        max_height: h,
        max_fps: fps,
    };
    assert_eq!(set.limits_for(Codec::H264), Some(limits(3840, 2160, 60)));
    assert_eq!(set.limits(), Some(limits(1920, 1080, 60)));
    let without = set.without(&[(Codec::Av1, DecoderBackend::MediaCodec)]);
    assert_eq!(without.limits(), Some(limits(3840, 2160, 60)));
    assert_eq!(without.limits_for(Codec::Av1), None);
    assert!(matches!(
        set.open(Codec::Av1),
        Err(CodecError::DecoderUnavailable(DecoderBackend::MediaCodec))
    ));
    assert!(matches!(
        create_decoder(Codec::H264, DecoderBackend::MediaCodec),
        Err(CodecError::DecoderUnavailable(DecoderBackend::MediaCodec))
    ));
    assert_eq!(DecoderSet::openh264().limits(), None);
    assert_eq!(DecoderSet::openh264().limits_for(Codec::H264), None);
}
