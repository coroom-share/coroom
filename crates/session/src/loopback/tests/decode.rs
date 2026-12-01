use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use coroom_codec::{Codec, CodecError, DecoderBackend, VideoFormat};

use super::decoder_fakes::{av1_set, fake_opener, run_decode};
use crate::loopback::{DecodeControl, Shared};

#[test]
fn the_software_decoder_switches_live() {
    let control = DecodeControl::new(av1_set());
    assert!(
        control
            .usable()
            .available()
            .contains(&(Codec::Av1, DecoderBackend::Vaapi))
    );
    control.set_software_only(true);
    assert!(control.take_reopen());
    assert!(control.take_renegotiation());
    assert!(
        control
            .usable()
            .available()
            .iter()
            .all(|(_, backend)| *backend == DecoderBackend::Software)
    );
    control.set_software_only(true);
    assert!(!control.take_reopen(), "no change, no reopen");
    control.set_software_only(false);
    assert!(control.take_reopen());
    assert_eq!(control.usable().available().len(), 3);
}

#[test]
fn a_new_stream_from_the_host_reopens_the_decoder() {
    let control = DecodeControl::new(av1_set());
    control.restart();
    assert!(control.take_reopen());
    assert!(!control.take_reopen(), "once");
    assert!(!control.take_renegotiation());
    assert_eq!(control.usable().available().len(), 3);
}

#[test]
fn a_broken_decoder_falls_back_to_the_next_backend() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let control = DecodeControl::new(av1_set()).with_opener(fake_opener(
        vec![(Codec::Av1, DecoderBackend::Vaapi)],
        Arc::clone(&seen),
    ));
    control.request(Codec::Av1, VideoFormat::SDR_420);
    let shared = Shared::default();
    let frames: Vec<(u64, bool)> = (1..=12).map(|id| (id, true)).collect();
    let decoded = run_decode(&control, &shared, &frames);
    assert_eq!(shared.counters.decoder_fallbacks.load(Ordering::Relaxed), 1);
    assert_eq!(decoded, (5..=12).collect::<Vec<_>>());
    assert_eq!(
        control.usable().available(),
        &[
            (Codec::Av1, DecoderBackend::Software),
            (Codec::H264, DecoderBackend::Software)
        ]
    );
    assert!(!control.take_renegotiation());
}

#[test]
fn without_working_decoders_the_guest_renegotiates_without_the_codec() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let control = DecodeControl::new(av1_set()).with_opener(fake_opener(
        vec![
            (Codec::Av1, DecoderBackend::Vaapi),
            (Codec::Av1, DecoderBackend::Software),
        ],
        Arc::clone(&seen),
    ));
    control.request(Codec::Av1, VideoFormat::SDR_420);
    let shared = Shared::default();
    let frames: Vec<(u64, bool)> = (1..=20).map(|id| (id, true)).collect();
    assert!(run_decode(&control, &shared, &frames).is_empty());
    assert!(control.take_renegotiation());
    assert_eq!(
        control.usable().available(),
        &[(Codec::H264, DecoderBackend::Software)]
    );
    assert_eq!(seen.lock().unwrap().len(), 8);
    control.request(Codec::H264, VideoFormat::SDR_420);
    let decoded = run_decode(&control, &shared, &[(21, false), (22, true), (23, false)]);
    assert_eq!(decoded, vec![22, 23], "waits for the new codec's keyframe");
}

#[test]
fn an_unannounced_codec_or_format_excludes_nothing() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let inner = fake_opener(Vec::new(), Arc::clone(&seen));
    let control = DecodeControl::new(av1_set()).with_opener(Box::new(move |set, codec, format| {
        if format.is_default() {
            inner(set, codec, format)
        } else {
            Err(CodecError::Unsupported("4:2:0 only".into()))
        }
    }));
    assert!(control.announces(Codec::Av1, VideoFormat::SDR_420));
    assert!(!control.announces(Codec::Av1, VideoFormat::SDR_444));
    assert!(!control.announces(Codec::Hevc, VideoFormat::SDR_420));
    let shared = Shared::default();
    for (codec, format) in [
        (Codec::Av1, VideoFormat::SDR_444),
        (Codec::Hevc, VideoFormat::SDR_420),
    ] {
        control.request(codec, format);
        assert!(run_decode(&control, &shared, &[(1, true), (2, false)]).is_empty());
        assert!(
            control.take_renegotiation(),
            "{codec} {format}: announced again"
        );
        assert_eq!(control.usable().available().len(), 3, "{codec} {format}");
    }
    control.request(Codec::Av1, VideoFormat::SDR_420);
    assert_eq!(
        run_decode(&control, &shared, &[(3, true), (4, false)]),
        vec![3, 4]
    );
}

#[test]
fn after_a_lost_group_frames_wait_for_the_next_keyframe() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let control =
        DecodeControl::new(av1_set()).with_opener(fake_opener(Vec::new(), Arc::clone(&seen)));
    control.request(Codec::Av1, VideoFormat::SDR_420);
    let shared = Shared::default();
    let frames = [
        (1, false),
        (2, false),
        (3, true),
        (4, false),
        (6, false),
        (7, false),
        (8, true),
        (9, false),
    ];
    let decoded = run_decode(&control, &shared, &frames);
    assert_eq!(decoded, vec![3, 4, 8, 9]);
    assert_eq!(*seen.lock().unwrap(), vec![3, 4, 8, 9]);
    assert!(shared.take_keyframe_request(), "a keyframe was requested");
}
