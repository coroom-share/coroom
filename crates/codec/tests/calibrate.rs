use std::time::Duration;

use coroom_codec::calibrate::{
    CachedChoice, CalibrationCache, CalibrationKey, CalibrationResult, choice_from, hard_frame,
    pick,
};
use coroom_codec::{Backend, Codec, EncoderConfig, VideoFormat};

fn result(backend: Backend, p50_ms: u64, p95_ms: u64) -> CalibrationResult {
    CalibrationResult {
        backend,
        opened: true,
        p50: Duration::from_millis(p50_ms),
        p95: Duration::from_millis(p95_ms),
        kbit_s: 9_000,
        samples: 25,
        peak_ratio_milli: 900,
        note: None,
    }
}

fn config() -> EncoderConfig {
    EncoderConfig {
        codec: Codec::Hevc,
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_kbps: 10_000,
        slices: 1,
        format: VideoFormat::SDR_420,
    }
}

#[test]
fn the_lowest_p95_wins_and_unopened_candidates_are_dropped() {
    let mut slow = result(Backend::VulkanVideo, 2, 10);
    let fast = result(Backend::Nvenc, 3, 4);
    let broken = CalibrationResult {
        opened: false,
        note: Some("does not open".into()),
        ..result(Backend::Amf, 0, 0)
    };
    assert_eq!(
        pick(&[slow.clone(), fast.clone(), broken.clone()]).map(|r| r.backend),
        Some(Backend::Nvenc)
    );
    slow.p95 = fast.p95;
    assert_eq!(
        pick(&[fast.clone(), slow.clone()]).map(|r| r.backend),
        Some(Backend::VulkanVideo)
    );
    assert_eq!(pick(&[broken]), None);
    assert!(fast.to_string().contains("p95 4.0 ms"));
}

#[test]
fn respecting_the_ceiling_comes_before_latency() {
    let fast_over = CalibrationResult {
        peak_ratio_milli: 6_000,
        ..result(Backend::Vaapi, 1, 2)
    };
    let slow_fits = CalibrationResult {
        peak_ratio_milli: 1_050,
        ..result(Backend::VulkanVideo, 2, 4)
    };
    assert!(!fast_over.fits() && slow_fits.fits());
    assert_eq!(
        pick(&[fast_over.clone(), slow_fits]).map(|r| r.backend),
        Some(Backend::VulkanVideo)
    );
    let slow_over = CalibrationResult {
        peak_ratio_milli: 2_000,
        ..result(Backend::Software, 5, 9)
    };
    assert_eq!(
        pick(&[slow_over, fast_over.clone()]).map(|r| r.backend),
        Some(Backend::Vaapi)
    );
    assert!(
        fast_over
            .to_string()
            .contains("does not respect the ceiling")
    );
}

#[cfg(feature = "ffmpeg")]
#[test]
fn the_peak_tolerance_is_the_ceiling_tolerance() {
    assert_eq!(
        coroom_codec::calibrate::PEAK_TOLERANCE,
        coroom_codec::ffmpeg::encoder::CEILING_TOLERANCE
    );
}

#[test]
fn hard_frames_are_deterministic_and_change() {
    let a = hard_frame(96, 64, 7);
    assert_eq!(a.data, hard_frame(96, 64, 7).data);
    assert_ne!(a.data, hard_frame(96, 64, 8).data);
    assert_eq!(a.data.len(), 96 * 64 * 4);
}

fn key_with(adapter: &str, config: EncoderConfig) -> CalibrationKey {
    CalibrationKey::with_adapter(adapter, &config)
}

#[test]
fn the_cache_hits_on_the_same_key_and_misses_when_it_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("calibration.json");
    let key = key_with("Test GPU / 1.0", config());
    let mut cache = CalibrationCache::load(Some(&path));
    assert!(cache.lookup(&key).is_none(), "empty without a file");
    cache
        .store(choice_from(key.clone(), &result(Backend::Nvenc, 3, 4)))
        .unwrap();
    let reloaded = CalibrationCache::load(Some(&path));
    let hit = reloaded.lookup(&key).expect("hit");
    assert_eq!(hit.peak_ratio_milli, Some(900));
    assert_eq!(hit.backend(), Some(Backend::Nvenc));
    assert_eq!(hit.p95(), Duration::from_millis(4));
    let other_gpu = key_with("other GPU / 2.0", config());
    assert!(reloaded.lookup(&other_gpu).is_none());
    let bigger = EncoderConfig {
        width: 3840,
        height: 2160,
        ..config()
    };
    assert!(
        reloaded
            .lookup(&key_with("Test GPU / 1.0", bigger))
            .is_none()
    );
    let hdr = EncoderConfig {
        format: VideoFormat::HDR10_420,
        ..config()
    };
    assert!(reloaded.lookup(&key_with("Test GPU / 1.0", hdr)).is_none());
    let mut cache = reloaded;
    cache
        .store(choice_from(
            key.clone(),
            &result(Backend::VulkanVideo, 1, 2),
        ))
        .unwrap();
    assert_eq!(cache.entries().len(), 1);
    assert_eq!(
        cache.lookup(&key).and_then(CachedChoice::backend),
        Some(Backend::VulkanVideo)
    );
    cache.forget(&key);
    assert!(cache.lookup(&key).is_none());
    let mut old = choice_from(key.clone(), &result(Backend::Nvenc, 3, 4));
    old.peak_ratio_milli = None;
    let json = serde_json::to_string(&[old])
        .unwrap()
        .replace(",\"peak_ratio_milli\":null", "");
    std::fs::write(&path, json).unwrap();
    let old_cache = CalibrationCache::load(Some(&path));
    assert_eq!(old_cache.entries().len(), 1, "it is read");
    assert!(old_cache.lookup(&key).is_none(), "but it does not count");
}
