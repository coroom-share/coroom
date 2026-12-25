use super::*;

fn app() -> (tempfile::TempDir, Arc<App>) {
    let dir = tempfile::tempdir().expect("directory");
    let store = SealedStore::new(dir.path(), &[3u8; 32]).expect("store");
    (dir, Arc::new(App::new(store, "Test phone".to_owned())))
}

fn call(app: &Arc<App>, method: &str, args: &str) -> Value {
    serde_json::from_str(&app.call(method, args)).expect("JSON answer")
}

#[test]
fn host_of_drops_scheme_port_and_path() {
    assert_eq!(
        host_of("https://coroom.example.com:4433/x"),
        "coroom.example.com"
    );
    assert_eq!(host_of("https://coroom.example.com"), "coroom.example.com");
    assert_eq!(host_of("https://[2001:db8::1]:4433"), "[2001:db8::1]");
    assert_eq!(host_of("coroom.example.com"), "coroom.example.com");
}

#[test]
fn update_calls_answer_the_state() {
    let (dir, app) = app();
    let cache = dir.path().join("updates");
    let configured = call(
        &app,
        "update_configure",
        &json!({ "dir": cache, "check": true, "auto": true }).to_string(),
    );
    assert_eq!(configured["ok"]["stage"], json!("idle"));
    assert_eq!(configured["ok"]["auto"], json!(true));
    assert_eq!(configured["ok"]["enabled"], json!(true));
    let event = app.next_event(Duration::ZERO).expect("event");
    let event: Value = serde_json::from_str(&event).expect("json");
    assert_eq!(event["type"], json!("update"));
    assert_eq!(
        call(&app, "update_install", ""),
        json!({ "error": { "id": "update_close_room" } })
    );
    assert_eq!(
        call(&app, "update_set_auto", r#"{"on": false}"#)["ok"]["auto"],
        json!(false)
    );
    call(&app, "join", r#"{"code": "K7Q2MZ", "muted": false}"#);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut ended = false;
    while !ended && std::time::Instant::now() < deadline {
        if let Some(event) = app.next_event(Duration::from_millis(100)) {
            ended = event.contains("\"ended\"");
        }
    }
    assert!(ended);
    assert_eq!(
        call(&app, "update_state", "")["ok"]["room_open"],
        json!(false)
    );
}

#[test]
fn calls_answer_ok_or_error_in_json() {
    let (_dir, app) = app();
    let unknown = call(&app, "does_not_exist", "");
    assert_eq!(unknown["error"]["id"], json!("error_unknown"));
    assert!(!unknown.to_string().contains("does_not_exist"), "{unknown}");
    let bad = call(&app, "ask_to_join", "{\"user\": \"ana\"}");
    assert_eq!(bad["error"]["id"], json!("error_unknown"));
    let resumed = call(&app, "resume", "");
    assert_eq!(resumed["code"], json!(NOT_SIGNED_IN_CODE));
    assert!(!resumed.to_string().contains(NOT_SIGNED_IN), "{resumed}");
    assert!(call(&app, "friends", "{}")["error"]["id"].is_string());
    assert_eq!(
        call(&app, "ask_to_join", "{\"user\": 4}")["error"]["id"],
        json!("error_unknown")
    );
}

#[test]
fn avatars_come_from_the_cache_and_need_an_account_otherwise() {
    let (dir, app) = app();
    assert!(call(&app, "avatar", r#"{"user": 7}"#)["error"]["id"] == json!("error_unknown"));
    assert!(
        call(&app, "avatar", r#"{"user": 7, "version": 1}"#)
            .get("error")
            .is_some()
    );
    let png = b"\x89PNG example".to_vec();
    let version =
        coroom_transport::proto::api::avatar_version(&coroom_transport::crypto::sha256(&png));
    let path = AvatarCache::in_data_dir(dir.path()).path(7, version);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    std::fs::write(&path, &png).expect("write");
    assert_eq!(
        call(
            &app,
            "avatar",
            &format!(r#"{{"user": 7, "version": {version}}}"#)
        ),
        json!({ "ok": path.to_string_lossy() })
    );
}

#[test]
fn log_files_lists_the_written_logs_newest_first() {
    let (dir, app) = app();
    assert_eq!(call(&app, "log_files", ""), json!({ "ok": [] }));
    let logs = dir.path().join("logs");
    std::fs::create_dir_all(&logs).expect("directory");
    std::fs::write(logs.join("coroom.log"), "now\n").expect("write");
    std::fs::write(logs.join("coroom.1.log"), "before\n").expect("write");
    assert_eq!(
        call(&app, "log_files", ""),
        json!({ "ok": [
            logs.join("coroom.log").to_string_lossy(),
            logs.join("coroom.1.log").to_string_lossy(),
        ] })
    );
}

#[test]
fn route_and_roots_reach_the_transport() {
    let (_dir, app) = app();
    assert_eq!(
        call(
            &app,
            "set_route",
            r#"{"gateway": "198.51.100.9", "mtu": 1400}"#
        ),
        json!({ "ok": null })
    );
    assert_eq!(
        coroom_transport::nat::default_gateway(),
        Ok(std::net::Ipv4Addr::new(198, 51, 100, 9))
    );
    assert_eq!(
        call(&app, "set_route", r#"{"gateway": null}"#),
        json!({ "ok": null })
    );
    assert_eq!(
        call(&app, "set_roots", r#"{"pem": ""}"#),
        json!({ "ok": 0 })
    );
}

mod more;
