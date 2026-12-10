use super::fallback::{SOFT_KNEE, soft_limit};
use super::*;
use crate::{SAMPLES_PER_CHANNEL, rms_dbfs};

#[test]
fn the_fallback_soft_limit_is_linear_below_the_knee_and_bounded_above() {
    assert_eq!(soft_limit(0.5), 0.5);
    assert_eq!(soft_limit(-SOFT_KNEE), -SOFT_KNEE);
    assert!(soft_limit(5.0) <= 1.0 && soft_limit(5.0) > 0.99);
    assert!(soft_limit(-1.2) > -1.0);
    let mut last = -2.0;
    for i in -300..=300 {
        let y = soft_limit(i as f32 / 100.0);
        assert!(y >= last);
        last = y;
    }
}

fn tone_frame(freq: f64, amplitude: f64, index: usize) -> Vec<i16> {
    (index * SAMPLES_PER_CHANNEL..(index + 1) * SAMPLES_PER_CHANNEL)
        .map(|n| {
            ((2.0 * std::f64::consts::PI * freq * n as f64 / 48_000.0).sin() * amplitude * 32_767.0)
                as i16
        })
        .collect()
}

fn noise_frame(amplitude: f64, seed: &mut u64) -> Vec<i16> {
    (0..SAMPLES_PER_CHANNEL)
        .map(|_| {
            *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let v = ((*seed >> 33) as f64 / f64::from(u32::MAX >> 1)) * 2.0 - 1.0;
            (v * amplitude * 32_767.0) as i16
        })
        .collect()
}

#[test]
fn vad_tells_a_tone_from_silence_with_hysteresis() {
    let mut vad = Vad::new();
    let mut seed = 1;
    for _ in 0..100 {
        assert!(!vad.update(rms_dbfs(&noise_frame(0.001, &mut seed))));
    }
    let mut first = None;
    for i in 0..50 {
        if vad.update(rms_dbfs(&tone_frame(300.0, 0.3, i))) && first.is_none() {
            first = Some(i);
        }
    }
    assert_eq!(first, Some(1), "enters on the second frame");
    let mut off = None;
    for i in 0..60 {
        if !vad.update(rms_dbfs(&noise_frame(0.001, &mut seed))) && off.is_none() {
            off = Some(i);
        }
    }
    assert_eq!(off, Some(VAD_HANGOVER_FRAMES as usize - 1));
    assert!(vad.floor_dbfs() < -50.0, "{}", vad.floor_dbfs());
}

#[test]
fn the_processor_detects_voice_through_its_pipeline() {
    let basic = ProcessingOptions {
        noise_quality: NoiseQuality::Basic,
        ..ProcessingOptions::default()
    };
    let advanced = ProcessingOptions {
        noise_quality: NoiseQuality::Advanced,
        ..ProcessingOptions::default()
    };
    for options in [
        ProcessingOptions::default(),
        basic,
        advanced,
        ProcessingOptions::NONE,
    ] {
        let mut processor = VoiceProcessor::new(options).expect("processor");
        let mut feed = processor.render_feed();
        let mut seed = 7;
        let mut speaking_frames = 0;
        let mut silent_speaking = 0;
        for i in 0..300 {
            let mut frame = if (100..200).contains(&i) {
                noise_frame(0.001, &mut seed)
            } else {
                let envelope = 0.5 + 0.5 * ((i as f64) * 0.6).sin().abs();
                let mut tone = tone_frame(250.0, 0.3, i);
                for s in &mut tone {
                    *s = (f64::from(*s) * envelope) as i16;
                }
                tone
            };
            feed.feed_render(&[0; SAMPLES_PER_CHANNEL * 2], 2);
            let result = processor.process(&mut frame).expect("process");
            if std::env::var_os("COROOM_VAD_DEBUG").is_some() && i % 5 == 0 {
                println!(
                    "{i}: {:.1} dBFS floor {:.1} {}",
                    result.level_dbfs,
                    processor.vad().floor_dbfs(),
                    result.speaking
                );
            }
            if (10..100).contains(&i) && result.speaking {
                speaking_frames += 1;
            }
            if (140..200).contains(&i) && result.speaking {
                silent_speaking += 1;
            }
        }
        println!(
            "{}: {speaking_frames}/90 voice frames detected, {silent_speaking}/60 in silence",
            processor.backend()
        );
        assert!(speaking_frames >= 80, "{options:?}: {speaking_frames}");
        assert_eq!(silent_speaking, 0, "{options:?}");
    }
}

#[test]
fn what_the_platform_already_does_is_not_done_twice() {
    let all = ProcessingOptions::default();
    assert_eq!(all.without_platform(crate::PlatformProcessing::NONE), all);
    let voice = crate::PlatformProcessing {
        echo_cancellation: true,
        noise_suppression: true,
        gain_control: true,
    };
    assert_eq!(all.without_platform(voice), ProcessingOptions::NONE);
    let processor =
        VoiceProcessor::new(all.without_platform(voice)).expect("processor without anything");
    assert!(!processor.echo_cancellation());
    assert_eq!(processor.backend(), "none");
    let echo_only = crate::PlatformProcessing {
        echo_cancellation: true,
        ..crate::PlatformProcessing::NONE
    };
    assert_eq!(
        all.without_platform(echo_only),
        ProcessingOptions {
            echo_cancellation: false,
            ..all
        }
    );
    assert_eq!(
        ProcessingOptions::NONE.without_platform(crate::PlatformProcessing::NONE),
        ProcessingOptions::NONE
    );
}

#[test]
fn processing_reports_its_backend() {
    let processor = VoiceProcessor::new(ProcessingOptions::NONE).expect("processor");
    assert_eq!(processor.backend(), "none");
    assert!(!processor.echo_cancellation());
    let full = VoiceProcessor::new(ProcessingOptions::default()).expect("processor");
    let basic = VoiceProcessor::new(ProcessingOptions {
        noise_quality: NoiseQuality::Basic,
        ..ProcessingOptions::default()
    })
    .expect("processor");
    if ProcessingOptions::default().uses_model() {
        assert_eq!(full.backend(), "model");
    } else {
        assert_eq!(full.backend(), basic.backend());
    }
    if crate::platform::apm::ENABLED {
        assert_eq!(basic.backend(), "webrtc");
        assert!(full.echo_cancellation() && basic.echo_cancellation());
    } else {
        assert_eq!(basic.backend(), "fallback");
    }
    assert!(!ProcessingOptions::NONE.uses_model());
    assert!(ProcessingOptions::NONE.is_none() && !ProcessingOptions::default().is_none());
    assert!(!backend_label().is_empty());
    let mut short = [0i16; 10];
    let mut processor = processor;
    assert!(processor.process(&mut short).is_err());
}
