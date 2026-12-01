use coroom_transport::signal::{SIGNAL_PATH, ServerUrl};

#[test]
fn urls_are_parsed() {
    let url = ServerUrl::parse("https://coroom.example.com").expect("url");
    assert_eq!(url.host, "coroom.example.com");
    assert_eq!(url.port, 443);
    assert_eq!(url.authority, "coroom.example.com:443");
    assert_eq!(url.path, SIGNAL_PATH);

    let url = ServerUrl::parse("https://127.0.0.1:4433/").expect("url");
    assert_eq!((url.host.as_str(), url.port), ("127.0.0.1", 4433));
    assert_eq!(url.path, SIGNAL_PATH);

    let url = ServerUrl::parse("https://[::1]:4433/other").expect("url");
    assert_eq!(url.host, "::1");
    assert_eq!(url.authority, "[::1]:4433");
    assert_eq!(url.path, "/other");

    for bad in [
        "http://coroom.example.com",
        "https://",
        "https://[::1",
        "https://coroom.example.com:x",
        "https://user@coroom.example.com",
    ] {
        assert!(ServerUrl::parse(bad).is_err(), "{bad}");
    }
}
