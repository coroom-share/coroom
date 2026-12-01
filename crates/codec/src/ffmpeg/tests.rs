use rsmpeg::ffi;

use super::*;
use crate::{Backend, Codec, DecoderBackend};

#[test]
fn version_is_ffmpeg_8_or_newer() {
    let version = version();
    let major: u32 = version
        .trim_start_matches('n')
        .split('.')
        .next()
        .and_then(|major| major.parse().ok())
        .unwrap_or(0);
    assert!(major >= 8, "FFmpeg {version}");
    assert!(!library_dir().is_empty());
}

#[test]
fn every_combination_has_a_name() {
    for codec in Codec::PREFERENCE {
        for backend in Backend::ALL {
            let name = encoder_name(codec, backend);
            assert_eq!(
                name.is_none(),
                backend == Backend::Software && codec != Codec::Av1,
                "{codec} {backend}"
            );
        }
        for backend in DecoderBackend::ALL {
            assert!(!decoder_name(codec, backend).is_empty());
        }
    }
}

#[test]
fn missing_devices_fail_without_panicking() {
    if let Err(err) = create_device(ffi::AV_HWDEVICE_TYPE_CUDA) {
        assert!(err.starts_with("could not create the cuda device"), "{err}");
    }
}
