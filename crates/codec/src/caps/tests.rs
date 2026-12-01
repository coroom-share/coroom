use super::cache::{CACHED_PROBES, cached_or_probe, forget_cached, load_cached, read_cache};
use super::*;

#[test]
fn capabilities_cross_the_child_process_intact() {
    let mut caps = Capabilities::with(
        vec![
            (Codec::Av1, Backend::Nvenc),
            (Codec::Hevc, Backend::VulkanVideo),
            (Codec::H264, Backend::Software),
        ],
        vec![
            (Codec::Av1, DecoderBackend::Software),
            (Codec::H264, DecoderBackend::Software),
        ],
    );
    caps.ffmpeg_version = Some("8.1".to_owned());
    caps.rejected = vec!["encode AV1 with Vulkan Video: damaged image".to_owned()];
    caps.unavailable = vec!["encode HEVC with QSV: no GPU\nand another line".to_owned()];
    let wire = to_wire(&caps);
    assert!(!wire.contains('\n'), "{wire}");
    assert_eq!(from_wire(&wire), Some(caps));
    assert_eq!(from_wire("not json"), None);
}

fn probed(name: &str) -> Capabilities {
    let mut caps = Capabilities::openh264_only();
    caps.ffmpeg_version = Some(name.to_owned());
    caps
}

#[test]
fn the_cache_keeps_one_probe_per_fingerprint() {
    let dir = tempfile::tempdir().expect("directory");
    let path = dir.path().join("codecs.json");
    let never = || -> (Capabilities, bool) { panic!("should have come from the cache") };
    assert!(!cached_or_probe(&path, "a", || (probed("a"), true)).1);
    assert!(!cached_or_probe(&path, "b", || (probed("b"), true)).1);
    let (caps, from_cache) = cached_or_probe(&path, "a", never);
    assert!(from_cache);
    assert_eq!(caps.ffmpeg_version.as_deref(), Some("a"));
    assert_eq!(
        cached_or_probe(&path, "b", never)
            .0
            .ffmpeg_version
            .as_deref(),
        Some("b")
    );
    assert!(!cached_or_probe(&path, "c", || (probed("c"), false)).1);
    assert!(load_cached(&path, "c").is_none());
    for name in ["c", "d", "e", "f"] {
        cached_or_probe(&path, name, || (probed(name), true));
    }
    assert_eq!(read_cache(&path).len(), CACHED_PROBES);
    assert!(load_cached(&path, "f").is_some());
    assert!(load_cached(&path, "a").is_none(), "the oldest one goes");
    forget_cached(&path, "f").expect("forget");
    assert!(load_cached(&path, "f").is_none());
    assert_eq!(read_cache(&path).len(), CACHED_PROBES - 1);
    assert!(load_cached(&path, "e").is_some());
}

#[test]
fn concurrent_starts_probe_only_once() {
    let dir = tempfile::tempdir().expect("directory");
    let path = dir.path().join("codecs.json");
    let probes = std::sync::atomic::AtomicU32::new(0);
    let (first, second) = std::thread::scope(|scope| {
        let start = || {
            cached_or_probe(&path, "a", || {
                probes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(200));
                (probed("a"), true)
            })
        };
        let first = scope.spawn(start);
        let second = scope.spawn(start);
        (
            first.join().expect("thread"),
            second.join().expect("thread"),
        )
    });
    assert_eq!(probes.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(first.0.ffmpeg_version, second.0.ffmpeg_version);
    assert!(
        first.1 != second.1,
        "one probed and the other read the cache"
    );
}
