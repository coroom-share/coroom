#![cfg(all(feature = "mediacodec", not(target_os = "android")))]

mod mediacodec {
    mod info;
    mod setup;
}

use coroom_codec::mediacodec::AndroidDecoderInfo;

fn info(name: &str, mime: &str) -> AndroidDecoderInfo {
    AndroidDecoderInfo {
        name: name.to_owned(),
        mime: mime.to_owned(),
        hardware: true,
        secure_required: false,
        low_latency: false,
        adaptive_playback: false,
        max_width: 3840,
        max_height: 2160,
        max_fps: 60,
        achievable_fps: None,
        main10: false,
        yuv444: false,
    }
}
