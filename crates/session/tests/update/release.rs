use coroom_session::update::{DOWNLOADS, Package, RELEASES_PAGE, Release, newer_than};

fn sample(tag: &str, pre: bool) -> String {
    let digest = format!("sha256:{}", "ab".repeat(32));
    let base = format!("{DOWNLOADS}{tag}");
    let version = tag.trim_start_matches('v');
    format!(
        r#"{{"tag_name":"{tag}","html_url":"https://github.com/coroom-share/coroom/releases/tag/{tag}",
        "draft":false,"prerelease":{pre},"assets":[
          {{"name":"coroom-{version}-windows-x64.zip","browser_download_url":"{base}/coroom-{version}-windows-x64.zip","size":63963136,"digest":"{digest}"}},
          {{"name":"coroom-{version}-x64.msix","browser_download_url":"{base}/coroom-{version}-x64.msix","size":64000000,"digest":null}},
          {{"name":"coroom-{version}-android.apk","browser_download_url":"{base}/coroom-{version}-android.apk","size":31000000,"digest":"{digest}"}},
          {{"name":"coroom-{version}-android.apk.other","browser_download_url":"https://example.com/x.apk","size":1}}
        ]}}"#
    )
}

#[test]
fn only_newer_published_releases_count() {
    let update = newer_than("0.1.0", sample("v0.2.0", false).as_bytes())
        .expect("valid response")
        .expect("a newer one");
    assert_eq!(update.version, "0.2.0");
    assert!(update.url.ends_with("/tag/v0.2.0"));
    assert_eq!(
        newer_than("0.1.0", sample("v0.1.0", false).as_bytes()),
        Ok(None)
    );
    assert_eq!(
        newer_than("0.2.0", sample("v0.1.9", false).as_bytes()),
        Ok(None)
    );
    assert_eq!(
        newer_than("0.1.0", sample("v0.2.0", true).as_bytes()),
        Ok(None),
        "pre-releases do not notify"
    );
    assert!(newer_than("0.1.0", b"not json").is_err());
    assert!(newer_than("0.1.0", sample("latest", false).as_bytes()).is_err());
    let odd = r#"{"tag_name":"v9.0.0","html_url":"https://example.com/x"}"#;
    let odd = newer_than("0.1.0", odd.as_bytes())
        .expect("valid")
        .expect("newer");
    assert_eq!(odd.url, RELEASES_PAGE);
    assert!(odd.assets.is_empty(), "no `assets`, no packages");
}

#[test]
fn packages_are_chosen_by_name_with_their_digest() {
    let release = newer_than("2.0.6", sample("v2.1.0", false).as_bytes())
        .expect("valid")
        .expect("newer");
    let zip = release.asset(Package::WindowsZip).expect("zip");
    assert_eq!(zip.name, "coroom-2.1.0-windows-x64.zip");
    assert_eq!(zip.size, 63_963_136);
    assert_eq!(zip.sha256, Some([0xab; 32]));
    assert!(zip.url.starts_with(DOWNLOADS));
    let apk = release.asset(Package::AndroidApk).expect("apk");
    assert_eq!(apk.name, "coroom-2.1.0-android.apk");
    assert!(release.assets.iter().all(|a| a.url.starts_with(DOWNLOADS)));
    assert_eq!(release.assets.len(), 3);
    assert_eq!(
        release
            .assets
            .iter()
            .find(|a| a.name.ends_with(".msix"))
            .map(|a| a.sha256),
        Some(None),
        "no digest, no SHA-256"
    );
    assert_eq!(
        Package::WindowsZip.asset_name("2.1.0"),
        "coroom-2.1.0-windows-x64.zip"
    );
    assert_eq!(
        Package::AndroidApk.asset_name("2.1.0"),
        "coroom-2.1.0-android.apk"
    );
    assert!(Release::new("2.1.0").asset(Package::WindowsZip).is_none());
}
