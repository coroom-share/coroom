use super::*;
use crate::ui::app::VideoSupport;
use coroom_session::codec::Codec;

fn support(yuv444: &[Codec], hdr10: &[Codec], hdr_display: Option<bool>) -> VideoSupport {
    let labelled = |codecs: &[Codec]| codecs.iter().map(|c| (*c, format!("{c} (GPU)"))).collect();
    VideoSupport {
        yuv444: labelled(yuv444),
        hdr10: labelled(hdr10),
        decode_yuv444: Vec::new(),
        decode_hdr10: Vec::new(),
        hdr_display,
    }
}

#[test]
fn the_picker_offers_every_mode_but_the_test_source() {
    assert_eq!(
        ShareMode::PICKER,
        [ShareMode::Screen, ShareMode::Window, ShareMode::Nothing]
    );
}

#[test]
fn codec_and_encoder_choices_start_with_automatic() {
    let codecs: Vec<CodecChoice> = codec_choices().into_iter().map(|p| p.value).collect();
    assert_eq!(
        codecs,
        [
            CodecChoice::Auto,
            CodecChoice::Av1,
            CodecChoice::Hevc,
            CodecChoice::H264
        ]
    );
    assert_eq!(codec_choices()[0].label, "Automatic");
    let encoders = encoder_choices();
    assert_eq!(encoders.first().map(|p| p.value), Some(EncoderChoice::Auto));
    assert_eq!(
        encoders.last().map(|p| p.value),
        Some(EncoderChoice::Software)
    );
    assert_eq!(
        encoders.iter().any(|p| p.value == EncoderChoice::Vaapi),
        cfg!(target_os = "linux")
    );
}

#[test]
fn codec_of_maps_every_choice() {
    assert_eq!(codec_of(CodecChoice::Auto), None);
    assert_eq!(codec_of(CodecChoice::Av1), Some(Codec::Av1));
    assert_eq!(codec_of(CodecChoice::Hevc), Some(Codec::Hevc));
    assert_eq!(codec_of(CodecChoice::H264), Some(Codec::H264));
}

#[test]
fn the_chroma_hint_says_where_four_four_four_works() {
    assert!(chroma_hint_for(None, None).contains("Checking"));
    let none = support(&[], &[], None);
    assert!(chroma_hint_for(Some(&none), None).contains("Not available for sharing"));
    let mut decodes = none.clone();
    decodes.decode_yuv444 = vec![Codec::Hevc];
    assert!(chroma_hint_for(Some(&decodes), None).contains("As a guest"));
    let hevc = support(&[Codec::Hevc], &[], None);
    let auto = chroma_hint_for(Some(&hevc), None);
    assert!(
        auto.contains("Available with") && auto.contains("(GPU)"),
        "{auto}"
    );
    assert!(chroma_hint_for(Some(&hevc), Some(Codec::Hevc)).contains("Available with"));
    assert!(
        chroma_hint_for(Some(&hevc), Some(Codec::Av1)).contains("Not available with this codec")
    );
}

#[test]
fn the_hdr_hint_says_where_hdr_works_and_what_the_screen_shows() {
    assert!(hdr_hint_for(None, None).contains("Checking"));
    let none = support(&[], &[], Some(true));
    let text = hdr_hint_for(Some(&none), None);
    assert!(text.contains("no encoder") && text.contains("This screen shows HDR"));
    let av1 = support(&[], &[Codec::Av1], Some(false));
    let text = hdr_hint_for(Some(&av1), Some(Codec::Av1));
    assert!(text.contains("You share in HDR10") && text.contains("tone-mapped"));
    let text = hdr_hint_for(Some(&av1), Some(Codec::H264));
    assert!(text.contains("Not available with this codec"), "{text}");
    assert!(hdr_hint_for(Some(&support(&[], &[], None)), None).contains("If the screen"));
}

#[test]
fn the_app_hints_follow_the_chosen_codec() {
    let mut app = app();
    assert_eq!(chroma_hint(&app), chroma_hint_for(None, None));
    let video = support(&[Codec::Hevc], &[Codec::Av1], Some(false));
    app.video_support = Some(video.clone());
    for choice in [CodecChoice::Auto, CodecChoice::Av1, CodecChoice::Hevc] {
        app.settings.video.codec = choice;
        let codec = codec_of(choice);
        assert_eq!(chroma_hint(&app), chroma_hint_for(Some(&video), codec));
        assert_eq!(hdr_hint(&app), hdr_hint_for(Some(&video), codec));
    }
}
