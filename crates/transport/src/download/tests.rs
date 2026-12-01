use super::target::{Target, content_range};

#[test]
fn urls_and_redirections_resolve() {
    let target =
        Target::parse("https://github.com/ana/coroom/releases/download/v2.1.0/x.zip").expect("url");
    assert_eq!(target.host, "github.com");
    assert_eq!(target.port, 443);
    assert_eq!(target.authority, "github.com");
    assert_eq!(target.path, "/ana/coroom/releases/download/v2.1.0/x.zip");
    let moved = target
        .join("https://files.example.com:8443/a/b?signature=1#frag")
        .expect("absolute");
    assert_eq!(moved.authority, "files.example.com:8443");
    assert_eq!(moved.path, "/a/b?signature=1");
    assert_eq!(target.join("/other").expect("root").path, "/other");
    assert_eq!(
        target.join("y.zip").expect("relative").path,
        "/ana/coroom/releases/download/v2.1.0/y.zip"
    );
    assert_eq!(
        target
            .join("//cdn.example.com/z")
            .expect("scheme-relative")
            .host,
        "cdn.example.com"
    );
    assert!(target.join("http://example.com/x").is_err());
    assert!(Target::parse("http://example.com").is_err());
    assert_eq!(
        Target::parse("https://[::1]:4433").expect("v6").authority,
        "[::1]:4433"
    );
    assert_eq!(content_range("bytes 10-99/100"), Some((10, Some(100))));
    assert_eq!(content_range("bytes 10-99/*"), Some((10, None)));
    assert_eq!(content_range("something else"), None);
}
