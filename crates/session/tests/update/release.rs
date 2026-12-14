use coroom_session::update::{DOWNLOADS, RELEASES_PAGE, UpdateError, read_answer};

fn sample(version: &str) -> String {
    let sha = "ab".repeat(32);
    let zip = format!("coroom-{version}-windows-x64.zip");
    format!(
        r#"{{"format":1,"version":"{version}","url":"{RELEASES_PAGE}/tag/v{version}","assets":[
          {{"name":"{zip}","url":"{DOWNLOADS}v{version}/{zip}","size":1,"sha256":"{sha}"}}]}}"#
    )
}

#[test]
fn a_missing_file_means_no_release_and_other_statuses_are_network_errors() {
    assert_eq!(read_answer("0.1.0", 404, b"<html>"), Ok(None));
    let found = read_answer("0.1.0", 200, sample("0.2.0").as_bytes()).expect("valid");
    assert_eq!(found.map(|r| r.version), Some("0.2.0".to_owned()));
    assert!(matches!(
        read_answer("0.1.0", 503, b""),
        Err(UpdateError::Network(_))
    ));
    assert!(matches!(
        read_answer("0.1.0", 200, b"{}"),
        Err(UpdateError::Other(_))
    ));
}
