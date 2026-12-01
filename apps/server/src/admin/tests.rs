use http::StatusCode;

use super::{ADMIN_JS, ADMIN_PANELS_JS, ADMIN_USERS_JS, INDEX_HTML, static_file};
use crate::routes::Request;

#[test]
fn static_files_are_embedded_with_a_strict_policy() {
    let index = static_file(&Request::get("/admin/"));
    assert_eq!(index.status, StatusCode::OK);
    assert!(index.content_type.starts_with("text/html"));
    let html = String::from_utf8(index.body).expect("UTF-8");
    assert!(html.contains("lang=\"en\""), "page language");
    let without_namespace = html.replace("http://www.w3.org/2000/svg", "");
    assert!(
        !without_namespace.contains("http://") && !without_namespace.contains("https://"),
        "no CDN"
    );
    assert!(
        index
            .headers
            .iter()
            .any(|(name, value)| *name == "content-security-policy"
                && value.contains("default-src 'none'"))
    );
    assert_eq!(
        static_file(&Request::get("/admin/admin.css")).status,
        StatusCode::OK
    );
    assert_eq!(
        static_file(&Request::get("/admin/admin.js")).status,
        StatusCode::OK
    );
    for path in [
        "/admin/admin-views.css",
        "/admin/admin-users.js",
        "/admin/admin-panels.js",
    ] {
        assert_eq!(static_file(&Request::get(path)).status, StatusCode::OK);
    }
    assert_eq!(
        static_file(&Request::get("/admin/../secret")).status,
        StatusCode::NOT_FOUND
    );
    let css =
        String::from_utf8(static_file(&Request::get("/admin/admin.css")).body).expect("UTF-8");
    assert!(css.contains("color-scheme: light dark"));
    assert!(css.contains("system-ui"));
}

#[test]
fn the_admin_page_has_every_security_header_and_no_cookies() {
    let index = static_file(&Request::get("/admin/"));
    for name in [
        "content-security-policy",
        "x-frame-options",
        "referrer-policy",
        "x-content-type-options",
        "strict-transport-security",
    ] {
        assert!(
            index.headers.iter().any(|(header, _)| *header == name),
            "missing {name}"
        );
    }
    let csp = index
        .headers
        .iter()
        .find(|(name, _)| *name == "content-security-policy")
        .map(|(_, value)| *value)
        .unwrap_or_default();
    for directive in [
        "script-src 'self'",
        "frame-ancestors 'none'",
        "form-action 'none'",
        "base-uri 'none'",
    ] {
        assert!(csp.contains(directive), "CSP without {directive}: {csp}");
    }
    assert!(!csp.contains("unsafe-inline") && !csp.contains("unsafe-eval"));
    assert!(
        !index
            .headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("set-cookie"))
    );
    for js in [ADMIN_JS, ADMIN_USERS_JS, ADMIN_PANELS_JS] {
        assert!(!js.contains("document.cookie"));
        assert!(!js.contains("innerHTML") && !js.contains("outerHTML"));
        assert!(
            !js.contains("localStorage"),
            "the token does not outlive the tab"
        );
    }
    assert!(ADMIN_JS.contains("sessionStorage"));
    assert!(ADMIN_JS.contains("Authorization"));
    assert!(!INDEX_HTML.contains("<script>") && !INDEX_HTML.contains("style="));
}
