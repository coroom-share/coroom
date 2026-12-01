use coroom_server::alt_svc_value;
use coroom_server::routes::{HSTS, MAX_BODY, Request, Response, body_limit};
use coroom_transport::proto::api::AVATAR_MAX_BYTES;
use http::{HeaderMap, Method, StatusCode, header};

#[test]
fn query_parameters_are_found() {
    let mut request = Request::get("/api/v1/admin/usage");
    assert_eq!(request.query_param("month"), None);
    request.query = Some("month=2026-10&x".to_owned());
    assert_eq!(request.query_param("month"), Some("2026-10"));
    assert_eq!(request.query_param("x"), Some(""));
}

#[test]
fn only_the_avatar_upload_with_a_token_takes_a_larger_body() {
    let mut token = HeaderMap::new();
    token.insert(
        header::AUTHORIZATION,
        http::HeaderValue::from_static("Bearer abc"),
    );
    let none = HeaderMap::new();
    assert_eq!(
        body_limit(&Method::PUT, "/api/v1/me/avatar", &token),
        AVATAR_MAX_BYTES
    );
    assert_eq!(
        body_limit(&Method::PUT, "/api/v1/me/avatar/", &token),
        AVATAR_MAX_BYTES
    );
    assert_eq!(
        body_limit(&Method::PUT, "/api/v1/me/avatar", &none),
        MAX_BODY,
        "without a token, the normal limit"
    );
    assert_eq!(
        body_limit(&Method::POST, "/api/v1/me/avatar", &token),
        MAX_BODY
    );
    assert_eq!(body_limit(&Method::PUT, "/api/v1/me", &token), MAX_BODY);
    assert_eq!(
        body_limit(&Method::PUT, "/admin/me/avatar", &token),
        MAX_BODY
    );
}

#[test]
fn errors_have_code_and_message() {
    let response = Response::error(StatusCode::BAD_REQUEST, "bad_request", "bad request");
    assert_eq!(
        String::from_utf8(response.body.clone()).expect("UTF-8"),
        r#"{"error":"bad_request","message":"bad request"}"#
    );
    assert!(response.headers.contains(&("cache-control", "no-store")));
    assert!(response.headers.contains(&HSTS));
    assert!(response.headers.contains(&("x-frame-options", "DENY")));
    assert!(
        !response
            .headers
            .iter()
            .any(|(name, _)| name.starts_with("access-control-"))
    );
}

#[test]
fn alt_svc_announces_the_udp_port() {
    assert_eq!(alt_svc_value(443), "h3=\":443\"; ma=86400");
}
