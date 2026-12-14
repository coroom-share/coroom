use std::cmp::Ordering;

use coroom_proto::update::{DOWNLOADS, Package, RELEASES_PAGE, Release, Version, newer_than};

fn sample(version: &str) -> String {
    let sha = "ab".repeat(32);
    let base = format!("{DOWNLOADS}v{version}");
    format!(
        r#"{{"format":1,"version":"{version}","url":"{RELEASES_PAGE}/tag/v{version}","assets":[
          {{"name":"coroom-{version}-windows-x64.zip","url":"{base}/coroom-{version}-windows-x64.zip","size":63963136,"sha256":"{sha}"}},
          {{"name":"coroom-{version}-android.apk","url":"{base}/coroom-{version}-android.apk","size":31000000,"sha256":"{sha}"}},
          {{"name":"coroom-{version}-android.apk.other","url":"https://example.com/x.apk","size":1,"sha256":"{sha}"}}
        ]}}"#
    )
}

fn newer(current: &str, body: &str) -> Option<Release> {
    newer_than(current, body.as_bytes()).expect("valid latest.json")
}

#[test]
fn only_newer_versions_count() {
    assert_eq!(
        newer("0.1.0", &sample("0.2.0")).expect("newer").version,
        "0.2.0"
    );
    assert_eq!(newer("0.2.0", &sample("0.2.0")), None, "equal");
    assert_eq!(newer("0.2.1", &sample("0.2.0")), None, "older");
    assert_eq!(
        newer("0.2.0-rc.1", &sample("0.2.0"))
            .expect("newer")
            .version,
        "0.2.0"
    );
}

#[test]
fn a_file_lacking_a_field_or_of_another_format_is_refused() {
    assert!(newer_than("0.1.0", b"not json").is_err());
    let missing = sample("0.2.0").replace(r#""format":1,"#, "");
    let err = newer_than("0.1.0", missing.as_bytes()).expect_err("no format");
    assert!(err.contains("format"), "{err}");
    let missing = sample("0.2.0").replace(r#""size":31000000,"#, "");
    let err = newer_than("0.1.0", missing.as_bytes()).expect_err("no size");
    assert!(err.contains("size"), "{err}");
    let other = sample("0.2.0").replace(r#""format":1"#, r#""format":2"#);
    assert!(newer_than("0.1.0", other.as_bytes()).is_err());
    let tag = sample("0.2.0").replace(r#""version":"0.2.0""#, r#""version":"latest""#);
    assert!(newer_than("0.1.0", tag.as_bytes()).is_err());
    let sha = sample("0.2.0").replacen(&"ab".repeat(32), "abc", 1);
    assert!(newer_than("0.1.0", sha.as_bytes()).is_err());
    let extra = sample("0.2.0").replace(r#""format":1,"#, r#""format":1,"notes":"x","#);
    assert!(newer("0.1.0", &extra).is_some(), "added fields are ignored");
}

#[test]
fn packages_are_chosen_by_name_and_only_from_the_project_releases() {
    let release = newer("2.0.6", &sample("2.1.0")).expect("newer");
    assert_eq!(release.url, format!("{RELEASES_PAGE}/tag/v2.1.0"));
    let zip = release.asset(Package::WindowsZip).expect("zip");
    assert_eq!(zip.name, "coroom-2.1.0-windows-x64.zip");
    assert_eq!(zip.size, 63_963_136);
    assert_eq!(zip.sha256, Some([0xab; 32]));
    let apk = release.asset(Package::AndroidApk).expect("apk");
    assert_eq!(apk.name, "coroom-2.1.0-android.apk");
    assert_eq!(release.assets.len(), 2);
    assert!(release.assets.iter().all(|a| a.url.starts_with(DOWNLOADS)));
    let odd = sample("9.0.0").replace(
        &format!("{RELEASES_PAGE}/tag/v9.0.0"),
        "https://example.com/x",
    );
    assert_eq!(newer("0.1.0", &odd).expect("newer").url, RELEASES_PAGE);
}

#[test]
fn a_release_without_packages_has_the_tag_page() {
    let release = Release::new("2.1.0");
    assert_eq!(release.url, format!("{RELEASES_PAGE}/tag/v2.1.0"));
    assert!(release.asset(Package::WindowsZip).is_none());
}

fn v(text: &str) -> Version {
    Version::parse(text).expect("valid version")
}

#[test]
fn versions_parse_like_semver() {
    assert_eq!(
        v("v1.2.3"),
        Version {
            major: 1,
            minor: 2,
            patch: 3,
            pre: Vec::new()
        }
    );
    assert_eq!(v("1.2.3-rc.1+abc").pre, vec!["rc", "1"]);
    assert_eq!(v("0.1.0").to_string(), "0.1.0");
    assert_eq!(v("2.0.0-beta.2").to_string(), "2.0.0-beta.2");
    for bad in [
        "",
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.x.3",
        "1.2.3-",
        "1.2.3-a..b",
        "nightly",
    ] {
        assert!(Version::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn precedence_follows_the_spec() {
    let chain = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "1.0.1",
        "1.1.0",
        "2.0.0",
    ];
    for pair in chain.windows(2) {
        assert!(v(pair[0]) < v(pair[1]), "{} < {}", pair[0], pair[1]);
    }
    assert_eq!(v("1.0.0+a").cmp(&v("1.0.0+b")), Ordering::Equal);
}
