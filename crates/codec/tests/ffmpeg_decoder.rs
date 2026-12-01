#![cfg(feature = "ffmpeg")]

use coroom_codec::ffmpeg::FfmpegDecoder;
use coroom_codec::{Codec, DecodeOutput, Decoder, DecoderBackend, EncodedSlice};

#[test]
fn software_decoders_open() {
    for codec in Codec::PREFERENCE {
        let decoder = FfmpegDecoder::new(codec, DecoderBackend::Software)
            .unwrap_or_else(|err| panic!("{codec}: {err}"));
        assert_eq!(decoder.codec(), codec);
        assert_eq!(decoder.output_counts(), (0, 0));
    }
}

#[test]
fn software_decoders_ignore_gpu_output() {
    let decoder = FfmpegDecoder::with_output(
        Codec::Av1,
        DecoderBackend::Software,
        DecodeOutput::Gpu { vulkan: None },
    )
    .unwrap();
    assert!(!decoder.shares_presenter_device());
    assert_eq!(decoder.gpu_frames(), 0);
}

#[test]
fn garbage_does_not_panic() {
    let mut decoder = FfmpegDecoder::new(Codec::H264, DecoderBackend::Software).unwrap();
    let slice = EncodedSlice {
        frame_id: 3,
        index: 0,
        count: 1,
        keyframe: false,
        data: vec![0, 0, 0, 1, 0x65, 0xff, 0x00, 0x13],
    };
    let _ = decoder.decode(&[slice]);
    decoder.reset();
    assert_eq!(decoder.decode(&[]), Ok(None));
}
