#![no_main]

use coroom_fuzz::Bytes;
use coroom_proto::update::{DOWNLOADS, RELEASES_PAGE, Version, newer_than};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut input = Bytes::new(data);
    let current = String::from_utf8_lossy(input.chunk()).into_owned();
    let body = input.rest();
    if let Some(version) = Version::parse(&current) {
        assert_eq!(Version::parse(&version.to_string()), Some(version.clone()));
    }
    if let Ok(Some(release)) = newer_than(&current, body) {
        let found = Version::parse(&release.version).expect("a release has a version");
        assert!(Version::parse(&current).is_some_and(|own| found > own));
        assert!(release.url.starts_with(RELEASES_PAGE));
        assert!(release.assets.iter().all(|asset| asset.url.starts_with(DOWNLOADS)));
        assert!(release.assets.iter().all(|asset| asset.sha256.is_some()));
    }
});
